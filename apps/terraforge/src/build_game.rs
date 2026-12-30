//! Build your game: a folder anyone can run, with no Terra Forge needed.
//!
//! The game is Terra Forge's own program, copied and named for the game,
//! with `game.tfgame` beside it: the scene in the same file format as a
//! `.tfscene`, plus how the game starts. When the program finds that file it
//! starts in game mode ([`crate::game_mode`]) instead of the editor.
//! docs/BUILD-GAME.md; design: docs/design/2026-12-20-build-your-game-design.md.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{self, RichText};
use serde::{Deserialize, Serialize};
use tf_budget::Light;

use crate::app::EditorApp;
use crate::guide::{Spot, Spotted};
use crate::help::Note;
use crate::history::Snapshot;

/// The game's file, beside the program (inside the .app on a Mac).
pub const GAME_FILE: &str = "game.tfgame";
/// Inside the game file: how the game starts.
pub const GAME_INFO: &str = "build/game.json";
/// Inside the scene and game files: the icon (beside build/settings.json).
pub const ICON: &str = "build/icon.png";

/// The Build tab's settings, saved with the scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BuildSettings {
    /// The game's name: the window title and the program's file name.
    /// Empty: the scene's name.
    pub name: String,
    /// Opens full screen; otherwise in a window.
    pub full_screen: bool,
    /// Where the last build went, to build there again.
    pub folder: Option<PathBuf>,
    /// The icon, a PNG file's bytes (saved as its own entry).
    #[serde(skip)]
    pub icon: Option<Vec<u8>>,
}

impl Default for BuildSettings {
    fn default() -> Self {
        Self {
            name: String::new(),
            full_screen: true,
            folder: None,
            icon: None,
        }
    }
}

/// What a game file says about how to start it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameInfo {
    pub name: String,
    pub full_screen: bool,
    /// How the player plays: the words next to Play ("Third-person").
    pub player: String,
    /// Which Terra Forge built it.
    pub made_with: String,
    /// The C# scripts program, in the `scripts` folder, when there are scripts.
    pub scripts: Option<String>,
    /// The first scene's name, for Scene name and a Load scene back to it.
    pub scene: String,
}

impl GameInfo {
    pub fn player_kind(&self) -> tf_play::PlayerKind {
        tf_play::PlayerKind::ALL
            .into_iter()
            .find(|k| k.word() == self.player)
            .unwrap_or_default()
    }
}

/// A finished build.
#[derive(Clone, Debug, PartialEq)]
pub struct Built {
    pub folder: PathBuf,
    /// The program to start (the .app on a Mac).
    pub program: PathBuf,
    pub bytes: u64,
}

#[derive(Default)]
pub struct BuildState {
    pub settings: BuildSettings,
    pub committed: BuildSettings,
    pub open: bool,
    /// A build running on its own thread.
    running: Option<Receiver<Result<Built, String>>>,
    pub last: Option<Result<Built, String>>,
    /// Build was pressed with no screen shown at start: ask once.
    asking_no_start_screen: bool,
}

impl BuildState {
    pub fn building(&self) -> bool {
        self.running.is_some()
    }

    pub fn after_undo(&mut self) {
        self.committed = self.settings.clone();
    }
}

/// One line of Before you build.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub text: String,
    pub light: Light,
}

/// "Coin hunt!" to "Coin hunt": a name every computer takes for a file.
pub fn file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '\'') {
                c
            } else {
                ' '
            }
        })
        .collect();
    let t = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.trim_matches('.').trim().to_owned();
    if t.is_empty() { "My game".into() } else { t }
}

impl EditorApp {
    /// The game's name: the one typed in the Build tab, or the scene's.
    pub fn game_name(&self) -> String {
        let n = self.build.settings.name.trim();
        if n.is_empty() {
            match self.project.path {
                Some(_) => self.project.name(),
                None => "My game".into(),
            }
        } else {
            n.to_owned()
        }
    }

    /// File > Build your game...: the Build tab at the foot of the left column.
    pub fn open_build(&mut self) {
        self.build.open = true;
        self.help.build_open = true;
        self.help.tab = crate::help::HelpTab::Build;
        self.message = "Build your game is open at the foot of the left column.".into();
    }

    /// Before you build: the checks Terra Forge already has, in one list.
    pub fn before_build(&self) -> Vec<Check> {
        let mut out = Vec::new();
        let behaviours = &self.logic.behaviours;
        let issues = rules_to_fix(self);
        out.push(if issues == 0 {
            Check {
                text: "Game rules: nothing to fix".into(),
                light: Light::Fine,
            }
        } else {
            Check {
                text: format!(
                    "Game rules: {issues} thing{} to fix in Logic",
                    if issues == 1 { "" } else { "s" }
                ),
                light: Light::Over,
            }
        });
        let doc = &self.game_ui.doc;
        out.push(match doc.screens.iter().find(|s| s.shown_at_start) {
            Some(s) => Check {
                text: format!("Screens: {} shows at start", s.name),
                light: Light::Fine,
            },
            None if doc.screens.is_empty() => Check {
                text: "Screens: none, so the game starts straight into play".into(),
                light: Light::Close,
            },
            None => Check {
                text: "Screens: none is shown at start".into(),
                light: Light::Close,
            },
        });
        let ui_issues = self.game_ui_issues().len();
        if ui_issues > 0 {
            out.push(Check {
                text: format!(
                    "Menus and HUD: {ui_issues} thing{} to check",
                    if ui_issues == 1 { "" } else { "s" }
                ),
                light: Light::Close,
            });
        }
        let target = self.perf.budgets.picked();
        out.push(match &self.perf.counts {
            Some(c) => {
                let worst = tf_budget::Measure::ALL
                    .into_iter()
                    .map(|m| Light::of(c.get(m), target.limit(m)))
                    .max()
                    .unwrap_or(Light::Fine);
                Check {
                    text: match worst {
                        Light::Fine => format!("Fits the {} budget", target.name),
                        Light::Close => format!("Close to the {} budget", target.name),
                        Light::Over => {
                            format!("Over the {} budget: Performance says why", target.name)
                        }
                    },
                    light: worst,
                }
            }
            None => Check {
                text: "Performance: counted once the 3D view has drawn".into(),
                light: Light::Fine,
            },
        });
        // Sounds the rules play must be in the scene.
        let names: Vec<&str> = self.sound.store.names().collect();
        let missing: Vec<String> = self
            .logic
            .sounds_played()
            .into_iter()
            .filter(|n| tf_logic::find_sound(n, names.iter().copied()).is_none())
            .collect();
        if !missing.is_empty() {
            out.push(Check {
                text: format!("No sound called {} in this scene", missing.join(", ")),
                light: Light::Over,
            });
        }
        if crate::csharp_ui::has_scripts(behaviours) {
            out.push(match tf_csharp::find_dotnet() {
                Ok(_) => Check {
                    text: "C# scripts: .NET is here to build them into the game".into(),
                    light: Light::Fine,
                },
                Err(_) => Check {
                    text: "C# scripts: building them needs the .NET 10 SDK on this computer".into(),
                    light: Light::Over,
                },
            });
        } else {
            out.push(Check {
                text: "C# scripts: none, so no .NET needed".into(),
                light: Light::Fine,
            });
        }
        let phones = behaviours
            .values()
            .flatten()
            .flat_map(|b| b.graph.nodes())
            .any(|n| n.kind.op.is_phone());
        if phones {
            out.push(Check {
                text: "Phones: players can't join with a phone in a built game yet".into(),
                light: Light::Close,
            });
        }
        out
    }

    /// The game file: the scene as it is now, how the game starts, and the
    /// name of the scripts program when there is one.
    pub fn game_file_bytes(&mut self, scripts: Option<&str>) -> Result<Vec<u8>, String> {
        self.flush_logic_edits();
        self.flush_game_ui_edits();
        let mut file = self.scene_file(None)?;
        let info = GameInfo {
            name: self.game_name(),
            full_screen: self.build.settings.full_screen,
            player: self.play.player.kind.word().into(),
            made_with: crate::updater::CURRENT_VERSION.into(),
            scripts: scripts.map(str::to_owned),
            scene: self.project.name(),
        };
        self.bundle_levels(&mut file)?;
        file.put(
            GAME_INFO,
            serde_json::to_vec_pretty(&info).map_err(|e| e.to_string())?,
        );
        Ok(file.to_bytes())
    }

    /// Where Build game puts the game: the last folder, else `builds/<name>`
    /// beside the scene (or in Terra Forge's folder for an unsaved scene).
    pub fn build_folder(&self) -> PathBuf {
        if let Some(f) = &self.build.settings.folder {
            return f.clone();
        }
        let base = self
            .project
            .path
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| self.project.work_dir.clone());
        base.join("builds").join(file_name(&self.game_name()))
    }

    /// Build game: everything that reads the scene happens now; copying and
    /// building C# run on their own thread.
    pub fn start_build(&mut self) {
        if self.build.building() {
            return;
        }
        let has_scripts = crate::csharp_ui::has_scripts(&self.logic.behaviours);
        let program_name = has_scripts.then(tf_csharp::program_name);
        let bytes = match self.game_file_bytes(program_name) {
            Ok(b) => b,
            Err(e) => {
                self.build.last = Some(Err(format!("Couldn't write the game file: {e}")));
                return;
            }
        };
        let source = match this_program() {
            Ok(p) => p,
            Err(e) => {
                self.build.last = Some(Err(e));
                return;
            }
        };
        let folder = self.build_folder();
        let name = file_name(&self.game_name());
        let behaviours = has_scripts.then(|| self.logic.behaviours.clone());
        let work = self.project.work_dir.join("csharp");
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new()
            .name("build-game".into())
            .spawn(move || {
                let r = build(&source, &folder, &name, &bytes, behaviours.as_ref(), &work);
                let _ = tx.send(r);
            });
        match spawned {
            Ok(_) => {
                self.build.running = Some(rx);
                self.build.last = None;
                self.message = format!("Building {}...", self.game_name());
            }
            Err(e) => self.build.last = Some(Err(e.to_string())),
        }
    }

    /// Each frame: a build that finished says where it went.
    pub fn poll_build(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.build.running else {
            return;
        };
        match rx.try_recv() {
            Ok(r) => {
                self.build.running = None;
                match &r {
                    Ok(b) => {
                        self.message = format!(
                            "Built {} in {}, {}.",
                            self.game_name(),
                            b.folder.display(),
                            size_words(b.bytes)
                        );
                        self.build.settings.folder = Some(b.folder.clone());
                        self.build.committed.folder = Some(b.folder.clone());
                    }
                    Err(e) => {
                        self.notices.push(format!("Build game didn't finish: {e}"));
                        self.message = format!("Build game didn't finish: {e}");
                    }
                }
                self.build.last = Some(r);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.build.running = None;
                self.build.last = Some(Err("the build stopped part way.".into()));
            }
        }
    }

    /// Record a finished change to the Build tab in History.
    pub fn commit_build_change(&mut self, ctx: &egui::Context) {
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input();
        if busy || self.build.settings == self.build.committed {
            return;
        }
        let before = std::mem::replace(&mut self.build.committed, self.build.settings.clone());
        self.history
            .push("Changed the build settings", Snapshot::build(before));
    }

    /// The Build tab.
    pub fn build_panel(&mut self, ui: &mut egui::Ui) {
        if Self::heading_with_close(
            ui,
            "Build your game",
            "Closes Build your game. File > Build your game... opens it again.",
        ) {
            self.help.build_open = false;
            self.build.open = false;
            return;
        }
        ui.label(
            RichText::new(
                "Makes a folder with your game in it that anyone can run, with no Terra Forge needed.",
            )
            .weak(),
        );
        ui.add_space(6.0);
        egui::Grid::new("build_settings")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Game name");
                let mut name = self.build.settings.name.clone();
                let hint = self.game_name();
                let r = ui
                    .add(egui::TextEdit::singleline(&mut name).hint_text(hint))
                    .spot(Spot::Named("build.name"))
                    .note("Game name\nThe window's title and the program's name. Empty: the scene's name.");
                if r.changed() {
                    self.build.settings.name = name;
                }
                ui.end_row();

                ui.label("Icon");
                ui.horizontal(|ui| {
                    ui.label(if self.build.settings.icon.is_some() {
                        "Your picture"
                    } else {
                        "Terra Forge's"
                    });
                    if ui
                        .button("Choose...")
                        .spot(Spot::Named("build.icon"))
                        .note("Choose...\nA square PNG picture for the game's window and taskbar.")
                        .clicked()
                        && let Some(p) = crate::file_dialog::FileDialog::new()
                            .add_filter("PNG picture", &["png"])
                            .pick_file()
                    {
                        match std::fs::read(&p) {
                            Ok(b) if image::load_from_memory(&b).is_ok() => {
                                self.build.settings.icon = Some(b);
                            }
                            _ => self.message = "That file isn't a PNG picture Terra Forge can read.".into(),
                        }
                    }
                    if self.build.settings.icon.is_some() && ui.small_button("Use Terra Forge's").clicked() {
                        self.build.settings.icon = None;
                    }
                });
                ui.end_row();

                ui.label("For");
                ui.label(format!("This computer ({})", computer_name()))
                    .note("For\nA game is built for the kind of computer it is built on. Building for others comes later.");
                ui.end_row();

                ui.label("Opens");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.build.settings.full_screen, true, "Full screen");
                    ui.radio_value(&mut self.build.settings.full_screen, false, "In a window");
                });
                ui.end_row();

                ui.label("The player");
                ui.label(self.play.player.kind.word())
                    .note("The player\nHow the game is played, from the choice next to Play in the top bar, so what you tested is what you build.");
                ui.end_row();
            });
        ui.separator();
        ui.label(RichText::new("Before you build").strong());
        for c in self.before_build() {
            ui.horizontal(|ui| {
                let colour = match c.light {
                    Light::Fine => ui.visuals().widgets.noninteractive.fg_stroke.color,
                    Light::Close => ui.visuals().warn_fg_color,
                    Light::Over => ui.visuals().error_fg_color,
                };
                ui.label(RichText::new(c.light.word()).strong().color(colour));
                ui.label(c.text);
            });
        }
        ui.add_space(6.0);
        let no_start = !self.game_ui.doc.screens.is_empty()
            && !self.game_ui.doc.screens.iter().any(|s| s.shown_at_start);
        if self.build.asking_no_start_screen {
            ui.label(
                "No screen is shown at start, so the game starts straight into play. Build anyway?",
            );
            ui.horizontal(|ui| {
                if ui.button("Build anyway").clicked() {
                    self.build.asking_no_start_screen = false;
                    self.start_build();
                }
                if ui.button("Not yet").clicked() {
                    self.build.asking_no_start_screen = false;
                }
            });
        }
        ui.horizontal(|ui| {
            let building = self.build.building();
            let b = ui
                .add_enabled(!building, egui::Button::new(if building { "Building..." } else { "Build game" })).disabled_note("A build is running now. The bottom bar says when it is done.")
                .spot(Spot::Named("build.build"))
                .note("Build game\nMakes the game's folder. Building changes nothing in your scene.");
            if b.clicked() {
                if no_start {
                    self.build.asking_no_start_screen = true;
                } else {
                    self.start_build();
                }
            }
            let built = self.build.last.as_ref().and_then(|r| r.as_ref().ok()).cloned();
            if let Some(built) = &built {
                if ui
                    .button("Play the built game")
                    .spot(Spot::Named("build.play_built"))
                    .note("Play the built game\nStarts the program you built, so you test exactly what you would hand to someone.")
                    .clicked()
                {
                    self.play_built_game(built);
                }
                if ui.button("Open the folder").note("Open the folder\nShows the built game's folder.").clicked() {
                    open_in_files(&built.folder);
                }
            }
        });
        match &self.build.last {
            Some(Ok(b)) => {
                ui.label(
                    RichText::new(format!(
                        "Built to {}, {}.",
                        b.folder.display(),
                        size_words(b.bytes)
                    ))
                    .color(ui.visuals().hyperlink_color),
                );
                ui.label(RichText::new(UNSIGNED_NOTE).weak());
            }
            Some(Err(e)) => {
                ui.label(
                    RichText::new(format!("Build game didn't finish: {e}"))
                        .color(ui.visuals().error_fg_color),
                );
            }
            None => {}
        }
    }

    /// Start the built program, as a player would.
    pub fn play_built_game(&mut self, built: &Built) {
        let mut c =
            if cfg!(target_os = "macos") && built.program.extension().is_some_and(|e| e == "app") {
                let mut c = std::process::Command::new("open");
                c.arg(&built.program);
                c
            } else {
                std::process::Command::new(&built.program)
            };
        c.current_dir(&built.folder);
        match c.spawn() {
            Ok(_) => self.message = format!("Started {}.", self.game_name()),
            Err(e) => self.message = format!("Couldn't start the built game: {e}"),
        }
    }
}

const UNSIGNED_NOTE: &str = "The game isn't signed with a developer certificate yet, so the first time a player opens it Windows says \"Windows protected your PC\" (More info, then Run anyway) and a Mac asks them to right-click it and pick Open.";

/// How many things Logic's Things to fix lists, over every set of rules
/// made of boxes.
pub fn rules_to_fix(a: &EditorApp) -> usize {
    let targets = a.link_targets();
    a.logic
        .behaviours
        .values()
        .flatten()
        .filter(|b| b.script.is_none())
        .map(|b| tf_logic::check(b).len() + tf_logic::links::issues(b, &targets).len())
        .sum()
}

fn computer_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "Mac"
    } else {
        "Linux"
    }
}

pub fn size_words(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 10.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{mb:.1} MB")
    }
}

fn open_in_files(folder: &Path) {
    let opener = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(opener).arg(folder).spawn();
}

/// The program to copy: this Terra Forge. On Linux, the AppImage it was
/// started from; on a Mac, the .app it is in.
pub fn this_program() -> Result<PathBuf, String> {
    if let Some(image) = std::env::var_os("APPIMAGE") {
        return Ok(PathBuf::from(image));
    }
    let exe = std::env::current_exe()
        .map_err(|e| format!("Couldn't find Terra Forge's own program: {e}"))?;
    Ok(mac_bundle(&exe).unwrap_or(exe))
}

/// The .app a program is inside (`X.app/Contents/MacOS/x`), if any.
fn mac_bundle(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    (macos.file_name()? == "MacOS"
        && contents.file_name()? == "Contents"
        && app.extension().is_some_and(|e| e == "app"))
    .then(|| app.to_path_buf())
}

/// Copy `source` (a program, an AppImage or a .app) into `folder` named for
/// the game, put the game file where the program looks for it, and build
/// the C# scripts into `scripts/` when there are any.
pub fn build(
    source: &Path,
    folder: &Path,
    name: &str,
    game: &[u8],
    scripts: Option<&tf_logic::Behaviours>,
    work: &Path,
) -> Result<Built, String> {
    let io = |what: &str, e: std::io::Error| format!("{what}: {e}");
    std::fs::create_dir_all(folder)
        .map_err(|e| io(&format!("Couldn't make {}", folder.display()), e))?;
    let is_app = source.extension().is_some_and(|e| e == "app") && source.is_dir();
    let (program, data_dir) = if is_app {
        let app = folder.join(format!("{name}.app"));
        if app.exists() {
            std::fs::remove_dir_all(&app).map_err(|e| io("Couldn't replace the last build", e))?;
        }
        copy_dir(source, &app).map_err(|e| io("Couldn't copy Terra Forge", e))?;
        let resources = app.join("Contents").join("Resources");
        std::fs::create_dir_all(&resources).map_err(|e| io("Couldn't copy Terra Forge", e))?;
        rename_mac_app(&app, name);
        (app, resources)
    } else {
        let ext = if cfg!(target_os = "windows") {
            ".exe"
        } else if source
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("appimage"))
        {
            ".AppImage"
        } else {
            ""
        };
        let program = folder.join(format!("{name}{ext}"));
        if program.exists() {
            std::fs::remove_file(&program).map_err(|e| io("Couldn't replace the last build", e))?;
        }
        std::fs::copy(source, &program).map_err(|e| io("Couldn't copy Terra Forge", e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755));
        }
        (program, folder.to_path_buf())
    };
    std::fs::write(data_dir.join(GAME_FILE), game)
        .map_err(|e| io("Couldn't write the game file", e))?;
    if let Some(b) = scripts {
        let out = data_dir.join("scripts");
        let _ = std::fs::remove_dir_all(&out);
        tf_csharp::publish(b, work, &out).map_err(|e| e.message())?;
    }
    if is_app {
        sign_mac_app(&program);
    }
    Ok(Built {
        folder: folder.to_path_buf(),
        bytes: folder_size(folder),
        program,
    })
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = e.file_type()?;
        let dest = to.join(e.file_name());
        if t.is_dir() {
            copy_dir(&e.path(), &dest)?;
        } else if t.is_symlink() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(std::fs::read_link(e.path())?, &dest)?;
        } else {
            std::fs::copy(e.path(), &dest)?;
        }
    }
    Ok(())
}

/// The Mac's name for the app: the game's, not Terra Forge's.
fn rename_mac_app(app: &Path, name: &str) {
    let plist = app.join("Contents").join("Info.plist");
    let Ok(text) = std::fs::read_to_string(&plist) else {
        return;
    };
    let mut out = text.clone();
    for key in ["CFBundleName", "CFBundleDisplayName"] {
        let tag = format!("<key>{key}</key>");
        if let Some(at) = out.find(&tag) {
            let rest = &out[at + tag.len()..];
            if let (Some(s), Some(e)) = (rest.find("<string>"), rest.find("</string>")) {
                let start = at + tag.len() + s + "<string>".len();
                let end = at + tag.len() + e;
                if start <= end {
                    let escaped = name.replace('&', "&amp;").replace('<', "&lt;");
                    out.replace_range(start..end, &escaped);
                }
            }
        }
    }
    if out != text {
        let _ = std::fs::write(&plist, out);
    }
}

/// A changed .app must be signed again before a Mac with Apple Silicon
/// starts it: signed for this computer (ad hoc), not with a certificate.
fn sign_mac_app(app: &Path) {
    if cfg!(target_os = "macos") {
        let _ = std::process::Command::new("codesign")
            .args(["--force", "--deep", "--sign", "-"])
            .arg(app)
            .output();
    }
}

fn folder_size(p: &Path) -> u64 {
    let Ok(m) = std::fs::symlink_metadata(p) else {
        return 0;
    };
    if m.is_dir() {
        std::fs::read_dir(p)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| folder_size(&e.path()))
            .sum()
    } else {
        m.len()
    }
}

/// The game file a program started as a game should open: `--game <file>`,
/// else `game.tfgame` beside the program (beside the AppImage, or in the
/// .app's Resources).
pub fn find_game() -> Option<PathBuf> {
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        if a == "--game" {
            return args.next().map(PathBuf::from);
        }
    }
    if let Some(image) = std::env::var_os("APPIMAGE") {
        let p = Path::new(&image).parent()?.join(GAME_FILE);
        return p.is_file().then_some(p);
    }
    let exe = std::env::current_exe().ok()?;
    let beside = exe.parent()?.join(GAME_FILE);
    if beside.is_file() {
        return Some(beside);
    }
    let resources = exe.parent()?.parent()?.join("Resources").join(GAME_FILE);
    resources.is_file().then_some(resources)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_names_make_file_names() {
        assert_eq!(file_name("Coin hunt"), "Coin hunt");
        assert_eq!(file_name("  Coin/hunt: 2!  "), "Coin hunt 2");
        assert_eq!(file_name("..."), "My game");
        assert_eq!(file_name(""), "My game");
    }

    #[test]
    fn the_mac_app_is_found_from_its_program() {
        let exe = Path::new("/Applications/TerraForge.app/Contents/MacOS/terraforge");
        assert_eq!(
            mac_bundle(exe),
            Some(PathBuf::from("/Applications/TerraForge.app"))
        );
        assert_eq!(mac_bundle(Path::new("/usr/bin/terraforge")), None);
    }

    #[test]
    fn a_mac_app_gets_the_games_name() {
        let dir = std::env::temp_dir().join(format!("tf-build-plist-{}", std::process::id()));
        let contents = dir.join("Game.app").join("Contents");
        std::fs::create_dir_all(&contents).unwrap();
        std::fs::write(
            contents.join("Info.plist"),
            "<dict><key>CFBundleName</key>\n<string>TerraForge</string><key>CFBundleDisplayName</key><string>TerraForge</string></dict>",
        )
        .unwrap();
        rename_mac_app(&dir.join("Game.app"), "Coin & hunt");
        let text = std::fs::read_to_string(contents.join("Info.plist")).unwrap();
        assert_eq!(
            text.matches("<string>Coin &amp; hunt</string>").count(),
            2,
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_build_copies_the_program_and_writes_the_game_file() {
        let dir = std::env::temp_dir().join(format!("tf-build-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("terraforge-program");
        std::fs::write(&source, b"pretend program").unwrap();
        let out = dir.join("builds").join("Coin hunt");
        let built = build(&source, &out, "Coin hunt", b"game bytes", None, &dir).unwrap();
        let program = if cfg!(target_os = "windows") {
            out.join("Coin hunt.exe")
        } else {
            out.join("Coin hunt")
        };
        assert_eq!(built.program, program);
        assert_eq!(std::fs::read(&program).unwrap(), b"pretend program");
        assert_eq!(std::fs::read(out.join(GAME_FILE)).unwrap(), b"game bytes");
        assert_eq!(built.bytes, 25);
        // Building again replaces the last build.
        build(&source, &out, "Coin hunt", b"newer", None, &dir).unwrap();
        assert_eq!(std::fs::read(out.join(GAME_FILE)).unwrap(), b"newer");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
