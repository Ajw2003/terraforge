//! Game mode: Terra Forge's program running a built game. It opens the game
//! file ([`crate::build_game::GAME_FILE`]) and plays it at once, full
//! screen or in a window, with the game's screens and nothing of the editor:
//! no top bar, panels, menus, guides, autosave or updater. Esc shows the
//! game's Pause screen, or a small one with Resume and Quit.
//! docs/BUILD-GAME.md.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Align2, Color32, Key, RichText};

use crate::app::EditorApp;
use crate::build_game::{GAME_FILE, GAME_INFO, GameInfo, ICON, file_name};
use crate::project::SceneFile;

pub struct GameMode {
    pub info: GameInfo,
    /// The game file, where its levels are (levels.rs).
    pub file: std::path::PathBuf,
    /// The built-in pause is up (the game has no screen named Pause).
    pub paused: bool,
    /// Why the game can't go on: it couldn't start, or a rule went wrong.
    pub ended: Option<String>,
    /// The window was asked to close.
    closing: bool,
    /// The window had the keyboard last frame: leaving it pauses the game.
    was_focused: bool,
    full_screen: bool,
}

/// The game file a path names: the file itself, or `game.tfgame` in a
/// built game's folder (or in its Mac app).
pub fn game_file_in(path: &Path) -> PathBuf {
    if path.is_dir() {
        let beside = path.join(GAME_FILE);
        if beside.is_file() {
            return beside;
        }
        if let Ok(read) = std::fs::read_dir(path) {
            for e in read.flatten() {
                let r = e.path().join("Contents").join("Resources").join(GAME_FILE);
                if r.is_file() {
                    return r;
                }
            }
        }
        return beside;
    }
    path.to_path_buf()
}

fn read_info(file: &SceneFile) -> GameInfo {
    file.get(GAME_INFO)
        .and_then(|b| serde_json::from_slice(b).ok())
        .unwrap_or_default()
}

/// Run a built game in a window of its own.
pub fn run_game(path: &Path) -> eframe::Result {
    let path = game_file_in(path);
    let (info, icon) = match SceneFile::read(&path) {
        Ok(f) => (read_info(&f), f.get(ICON).map(<[u8]>::to_vec)),
        Err(_) => (GameInfo::default(), None),
    };
    let title = if info.name.trim().is_empty() {
        "Game".to_owned()
    } else {
        info.name.clone()
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(&title)
        .with_inner_size([1280.0, 720.0])
        .with_min_inner_size([640.0, 360.0])
        .with_fullscreen(info.full_screen);
    if let Some(icon) = icon.and_then(|b| image::load_from_memory(&b).ok()) {
        let rgba = icon.to_rgba8();
        viewport = viewport.with_icon(egui::IconData {
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw(),
        });
    }
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport,
        wgpu_options: crate::performance_ui::wgpu_options(),
        ..Default::default()
    };
    // The game's own name, so its window size is kept apart from Terra Forge's.
    let id = format!("{} (game)", file_name(&title));
    eframe::run_native(
        &id,
        options,
        Box::new(move |_cc| Ok(Box::new(EditorApp::for_game(&path)))),
    )
}

/// `--check-game`: play a built game for ten seconds with no window, and
/// say how it went. 0 when it played with no mistakes.
pub fn check_game(path: &Path) -> i32 {
    let mut app = EditorApp::for_game(path);
    let Some(g) = &app.game else { return 1 };
    let name = g.info.name.clone();
    if let Some(e) = &g.ended {
        eprintln!("{name}: {e}");
        return 1;
    }
    let mut steps = 0;
    for _ in 0..600 {
        let Some(s) = &mut app.play.session else {
            break;
        };
        let f = s.game.frame(1.0 / 60.0, &tf_play::Actions::default(), &[]);
        steps += f.steps;
        if let Some(e) = f.error {
            eprintln!("{name}: {}", e.line());
            return 1;
        }
        if s.game.stop_requested() {
            break;
        }
    }
    let screens: Vec<String> = app
        .play
        .session
        .as_ref()
        .map(|s| {
            s.ui.shown()
                .iter()
                .filter_map(|&i| app.game_ui.doc.screens.get(i).map(|x| x.name.clone()))
                .collect()
        })
        .unwrap_or_default();
    println!(
        "{name}: played {steps} steps as {}, with {} rule set{}. Screens up: {}.",
        app.play.player.kind.word(),
        app.play.session.as_ref().map_or(0, |s| s.game.running()),
        if app.play.session.as_ref().map_or(0, |s| s.game.running()) == 1 {
            ""
        } else {
            "s"
        },
        if screens.is_empty() {
            "none".into()
        } else {
            screens.join(", ")
        }
    );
    0
}

impl EditorApp {
    /// The editor set up to run the game in `path`, with play started.
    pub fn for_game(path: &Path) -> Self {
        let path = game_file_in(path);
        let file = SceneFile::read(&path);
        let info = file.as_ref().map(read_info).unwrap_or_default();
        // Models the scene brings back are written here; nothing else is.
        let work = std::env::temp_dir()
            .join("terraforge-games")
            .join(file_name(if info.name.is_empty() {
                "game"
            } else {
                &info.name
            }));
        let _ = std::fs::create_dir_all(&work);
        let mut app = Self::start(
            work,
            Default::default(),
            Default::default(),
            Default::default(),
            None,
        );
        app.left_off_open = false;
        app.guides.picker_open = false;
        app.settings.check_updates_on_start = false;
        app.game = Some(GameMode {
            file: path.clone(),
            full_screen: info.full_screen,
            info,
            paused: false,
            ended: None,
            closing: false,
            was_focused: false,
        });
        let ended = match file {
            Err(e) => Some(format!("The game's file couldn't be read: {e}.")),
            Ok(f) => app.start_game(&f, &path).err(),
        };
        if let Some(g) = &mut app.game {
            g.ended = ended;
        }
        app
    }

    /// Open the game's scene and start playing it.
    fn start_game(&mut self, file: &SceneFile, path: &Path) -> Result<(), String> {
        let problems = self.load_scene_file(file);
        self.notices.extend(problems);
        self.mode = crate::layout::Mode::Scene;
        self.tool = crate::app::Tool::Look;
        let Some(g) = &self.game else {
            return Err("not a game".into());
        };
        self.play.player.kind = g.info.player_kind();
        let host = match &g.info.scripts {
            None => None,
            Some(program) => {
                let dir = path.parent().unwrap_or(Path::new("."));
                let p = dir.join("scripts").join(program);
                Some(
                    tf_csharp::ScriptHost::start_program(&p)
                        .map_err(|e| format!("The game's C# scripts didn't start: {e}"))?,
                )
            }
        };
        self.begin_play_with(host);
        if self.playing() {
            Ok(())
        } else {
            Err(format!("The game didn't start: {}", self.message))
        }
    }

    /// One frame of the game: the 3D view, the game's screens, and pause.
    pub fn game_frame(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if self.applied_settings.as_ref() != Some(&self.settings) {
            crate::theme::apply(ui.ctx(), &self.settings, &self.theme_watch.file);
            self.applied_settings = Some(self.settings.clone());
        }
        let ctx = ui.ctx().clone();
        self.game_keys(&ctx);
        // Away from the window, a game waits under its Paused box (play
        // itself pauses too), so coming back never finds it frozen.
        let focused = ctx.input(|i| i.focused);
        let left = self.game.as_mut().is_some_and(|g| {
            let left = g.was_focused && !focused;
            g.was_focused = focused;
            left
        });
        if left
            && self.playing()
            && let Some(g) = &mut self.game
            && !g.paused
            && g.ended.is_none()
        {
            g.paused = true;
            if let Some(s) = &mut self.play.session {
                s.game.world.clock.paused = true;
            }
        }
        let ended = self.game.as_ref().and_then(|g| g.ended.clone());
        let error = self
            .play
            .session
            .as_ref()
            .and_then(|s| s.logic_error.as_ref().map(|e| e.line()));
        egui::CentralPanel::no_frame().show(ui, |ui| {
            if ended.is_none() {
                self.viewport(ui, frame);
            }
            let rect = ui.max_rect();
            if let Some(text) = ended.or(error) {
                self.game_message(ui, rect, "The game stopped", &text, false);
            } else if self.game.as_ref().is_some_and(|g| g.paused) {
                self.game_message(ui, rect, "Paused", "", true);
            }
        });
        // Stop play (a box, a Quit button) ends the game.
        let stopped = self.game.as_ref().is_some_and(|g| g.ended.is_none()) && !self.playing();
        if stopped || self.game.as_ref().is_some_and(|g| g.closing) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.sound_frame();
    }

    /// Esc pauses (the game's own Pause screen when it has one), F11
    /// switches full screen, Tab frees the mouse.
    fn game_keys(&mut self, ctx: &egui::Context) {
        let (esc, f11, tab) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, Key::Escape),
                i.consume_key(egui::Modifiers::NONE, Key::F11),
                i.consume_key(egui::Modifiers::NONE, Key::Tab),
            )
        });
        if f11 && let Some(g) = &mut self.game {
            g.full_screen = !g.full_screen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(g.full_screen));
        }
        if tab && let Some(s) = &mut self.play.session {
            s.mouse_held = false;
            crate::play::free_mouse(ctx);
        }
        if esc {
            self.toggle_game_pause(ctx);
        }
    }

    /// Esc: back to the game from Paused; otherwise the game's own Pause
    /// screen (shown or hidden), or Paused when it has none.
    pub fn toggle_game_pause(&mut self, ctx: &egui::Context) {
        if self.game.as_ref().is_some_and(|g| g.paused) {
            self.resume_game();
            return;
        }
        let doc = &self.game_ui.doc;
        let pause_screen = doc.screen_index("Pause");
        let Some(s) = &mut self.play.session else {
            return;
        };
        s.mouse_held = false;
        crate::play::free_mouse(ctx);
        if let Some(at) = pause_screen {
            if s.ui.is_shown(at) {
                s.ui.hide(doc, "Pause");
            } else {
                s.ui.show(doc, "Pause");
            }
            return;
        }
        if let Some(g) = &mut self.game {
            g.paused = true;
            s.game.world.clock.paused = true;
        }
    }

    /// Resume on Paused: the game runs on.
    fn resume_game(&mut self) {
        if let Some(g) = &mut self.game {
            g.paused = false;
        }
        if let Some(s) = &mut self.play.session {
            s.game.world.clock.paused = false;
        }
    }

    /// A box in the middle of the game: Paused (Resume, Quit) or why the
    /// game stopped (Quit).
    fn game_message(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        title: &str,
        text: &str,
        resume: bool,
    ) {
        ui.painter()
            .rect_filled(rect, 0.0, Color32::from_black_alpha(150));
        let mut quit = false;
        let mut go_on = false;
        egui::Area::new(egui::Id::unique("game_message"))
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .inner_margin(24.0)
                    .show(ui, |ui| {
                        ui.set_max_width(420.0);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(title).size(28.0).strong());
                            if !text.is_empty() {
                                ui.add_space(8.0);
                                ui.label(text);
                            }
                            ui.add_space(12.0);
                            if resume && ui.button(RichText::new("Resume").size(18.0)).clicked() {
                                go_on = true;
                            }
                            if ui.button(RichText::new("Quit").size(18.0)).clicked() {
                                quit = true;
                            }
                        });
                    });
            });
        if go_on {
            self.resume_game();
        }
        if quit && let Some(g) = &mut self.game {
            g.closing = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a small game from the editor, then start it the way a player
    /// would: it opens straight into play with its screens, and nothing of
    /// the editor.
    #[test]
    fn a_built_game_starts_in_game_mode_and_plays() {
        let dir = std::env::temp_dir().join(format!("tf-game-mode-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = EditorApp::start(
            dir.clone(),
            Default::default(),
            Default::default(),
            Default::default(),
            None,
        );
        a.build.settings.name = "Coin hunt".into();
        a.play.player.kind = tf_play::PlayerKind::ThirdPerson;
        a.game_ui.add_ready("Main menu");
        a.flush_game_ui_edits();
        let bytes = a.game_file_bytes(None).unwrap();
        let game = dir.join(GAME_FILE);
        std::fs::write(&game, bytes).unwrap();

        let g = EditorApp::for_game(&dir);
        let mode = g.game.as_ref().expect("game mode");
        assert_eq!(mode.ended, None, "{:?}", g.notices);
        assert_eq!(mode.info.name, "Coin hunt");
        assert!(mode.info.full_screen);
        assert_eq!(g.play.player.kind, tf_play::PlayerKind::ThirdPerson);
        assert!(g.playing(), "play starts by itself");
        let s = g.play.session.as_ref().unwrap();
        let shown: Vec<&str> =
            s.ui.shown()
                .iter()
                .map(|&i| g.game_ui.doc.screens[i].name.as_str())
                .collect();
        assert_eq!(shown, vec!["Main menu"], "the main menu waits for Play");
        assert_eq!(check_game(&dir), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_game_file_says_so() {
        let g = EditorApp::for_game(Path::new("/no/such/game.tfgame"));
        let ended = g.game.as_ref().and_then(|m| m.ended.clone()).unwrap();
        assert!(ended.contains("couldn't be read"), "{ended}");
        assert_eq!(check_game(Path::new("/no/such/game.tfgame")), 1);
    }
}
