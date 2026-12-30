//! C# scripts in Logic mode and Play mode: adding a script, the script
//! editor, its [Tweak] values in the Inspector, getting the scripts ready
//! (built with the .NET 10 SDK, off the main thread) when Play is pressed,
//! and asking before running scripts that came with a scene file.
//! docs/CSHARP.md.

use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{self, RichText, text::LayoutJob};
use tf_csharp::{PrepareError, Prepared};
use tf_logic::Behaviour;

use crate::app::EditorApp;
use crate::help::Note;
use crate::layout::Mode;
use crate::ui_kit::{self, Kind};

/// Where .NET's download page is, for the setup note.
pub const DOTNET_DOWNLOAD: &str = "https://dotnet.microsoft.com/download/dotnet/10.0";

/// The scripts being got ready on another thread.
pub struct Preparing {
    rx: Receiver<Result<Prepared, PrepareError>>,
    /// Start playing once they are ready.
    pub then_play: bool,
}

/// What Logic mode knows about the scene's C# scripts.
#[derive(Default)]
pub struct ScriptsState {
    /// Each class with its [Tweak] values, from the last build.
    pub classes: std::collections::BTreeMap<String, tf_csharp::ClassInfo>,
    /// Mistakes from the last build.
    pub errors: Vec<tf_csharp::BuildError>,
    /// A mistake while playing, to show by the script: (file, line, words).
    pub run_error: Option<(String, Option<u32>, String)>,
    /// Why the last try didn't build, when it wasn't a mistake in a script.
    pub problem: Option<String>,
    /// The scene's scripts came with a scene file and haven't been allowed
    /// to run yet.
    pub untrusted: bool,
    pub preparing: Option<Preparing>,
    /// Asking whether to run scripts that came with a scene file.
    pub asking: bool,
}

/// Any C# behaviour in the scene.
pub fn has_scripts(b: &tf_logic::Behaviours) -> bool {
    b.values().flatten().any(|b| b.script.is_some())
}

fn work_root() -> std::path::PathBuf {
    std::env::temp_dir().join("terraforge-csharp")
}

impl EditorApp {
    /// Add a new C# behaviour to `owner`, with a starting script.
    pub fn add_script(&mut self, owner: &str) {
        let list = self.logic.behaviours.entry(owner.to_owned()).or_default();
        let taken = |c: &str| list.iter().any(|b| b.script.is_some() && b.class() == c);
        let mut n = 1;
        while taken(&format!("Script{n}")) {
            n += 1;
        }
        let name = format!("Script {n}");
        let class = tf_logic::class_name(&name);
        list.push(Behaviour::script(
            name.clone(),
            tf_csharp::starter_script(&class),
        ));
        self.logic.owner = Some(owner.to_owned());
        self.logic.open = list.len() - 1;
        self.logic.view = crate::graph_view::GraphView::default();
        self.logic.label(format!("Added {name}"));
        // The user wrote it here, so it may run.
        self.scripts.untrusted = false;
        self.message = format!(
            "Added the C# script {name}. Write it in the middle, then press Play. You can undo this."
        );
    }

    /// Turn the open Logic graph into a C# script with the same rules.
    pub fn graph_to_script(&mut self) {
        let Some(b) = self.logic.current_mut() else {
            return;
        };
        if b.script.is_some() {
            return;
        }
        // shortcut: C# scripts can't reach the player's walking and
        // animation yet; give the host those calls to lift this.
        if b.graph
            .nodes()
            .iter()
            .any(|n| n.kind.op.word().group == tf_logic::Group::Player)
        {
            self.message = format!(
                "{} walks or animates the player, which C# scripts can't do yet, so it stays as boxes. Show as C# still shows its C#.",
                b.name
            );
            return;
        }
        let text = tf_logic::csharp::text(b);
        let name = b.name.clone();
        b.script = Some(text);
        b.graph = Default::default();
        self.logic.label(format!("Turned {name} into C#"));
        self.scripts.untrusted = false;
        self.message = format!(
            "{name} is now a C# script with the same rules. Ctrl+Z turns it back into boxes."
        );
    }

    /// Build the scene's scripts on another thread. Play starts when they
    /// are ready if `then_play`.
    pub fn get_scripts_ready(&mut self, then_play: bool) {
        if self.scripts.preparing.is_some() {
            return;
        }
        let behaviours = self.logic.behaviours.clone();
        let (tx, rx) = channel();
        let started = std::thread::Builder::new()
            .name("csharp-build".into())
            .spawn(move || {
                let _ = tx.send(tf_csharp::prepare(&behaviours, &work_root()));
            });
        if let Err(e) = started {
            self.message = format!("Couldn't start getting the C# scripts ready: {e}");
            return;
        }
        self.scripts.preparing = Some(Preparing { rx, then_play });
        self.message = "Getting your C# scripts ready. The first time takes a few seconds.".into();
    }

    /// Each frame: pick up scripts that finished getting ready.
    pub fn poll_scripts(&mut self, ctx: &egui::Context) {
        let Some(p) = &self.scripts.preparing else {
            return;
        };
        let then_play = p.then_play;
        let result = match p.rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err(PrepareError::Failed(
                "Getting the C# scripts ready stopped unexpectedly.".into(),
            )),
        };
        self.scripts.preparing = None;
        self.took_scripts(result, then_play);
        ctx.request_repaint();
    }

    pub fn took_scripts(&mut self, result: Result<Prepared, PrepareError>, then_play: bool) {
        match result {
            Ok(ready) => {
                self.scripts.errors.clear();
                self.scripts.problem = None;
                self.scripts.classes = ready
                    .classes
                    .iter()
                    .map(|c| (c.class.clone(), c.clone()))
                    .collect();
                if then_play {
                    self.begin_play(Some(ready));
                } else {
                    self.message = "The C# scripts have no mistakes.".into();
                }
            }
            Err(e) => {
                let words = e.message();
                self.notices.push(words.clone());
                self.message = if then_play {
                    format!("{words} Play didn't start.")
                } else {
                    words
                };
                match e {
                    PrepareError::Build(errors) => {
                        self.scripts.problem = None;
                        self.scripts.errors = errors;
                        if then_play {
                            self.show_first_script_mistake();
                        }
                    }
                    other => {
                        self.scripts.errors.clear();
                        self.scripts.problem = Some(other.message());
                    }
                }
            }
        }
    }

    /// Open the script the first build mistake is in.
    fn show_first_script_mistake(&mut self) {
        let Some(file) = self.scripts.errors.iter().find_map(|e| e.file.clone()) else {
            return;
        };
        self.open_script_file(&file);
    }

    /// Open the C# behaviour whose file is `file`, such as `Door.cs`.
    pub fn open_script_file(&mut self, file: &str) {
        let found = self.logic.behaviours.iter().find_map(|(key, list)| {
            list.iter()
                .position(|b| b.script.is_some() && format!("{}.cs", b.class()) == file)
                .map(|i| (key.clone(), i))
        });
        if let Some((key, i)) = found {
            if self.mode != Mode::Logic {
                self.set_mode(Mode::Logic);
            }
            self.logic.owner = Some(key);
            self.logic.open = i;
            self.logic.view = crate::graph_view::GraphView::default();
        }
    }

    /// The question before running scripts that came with a scene file.
    pub fn trust_window(&mut self, ctx: &egui::Context) {
        if !self.scripts.asking {
            return;
        }
        let mut answer = None;
        egui::Window::new("Run this scene's C# scripts?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(
                    "This scene came with C# scripts. A script is a program: it runs on your \
                     computer with the same access you have, so it could read or change your files.",
                );
                ui.label("Run them only if you trust whoever made the scene. Logic graphs are always safe to play.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .button("Run the scripts")
                        .note("Plays with the scripts, and doesn't ask again for this scene.")
                        .clicked()
                    {
                        answer = Some(1);
                    }
                    if ui
                        .button("Play without them")
                        .note("Plays with the Logic graphs only.")
                        .clicked()
                    {
                        answer = Some(2);
                    }
                    if ui.button("Cancel").clicked() {
                        answer = Some(0);
                    }
                });
            });
        match answer {
            Some(1) => {
                self.scripts.asking = false;
                self.scripts.untrusted = false;
                self.start_play();
            }
            Some(2) => {
                self.scripts.asking = false;
                self.begin_play(None);
                if self.playing() {
                    self.message =
                        format!("Playing without the C# scripts. {}", crate::play::STOP_HINT);
                }
            }
            Some(0) => self.scripts.asking = false,
            _ => {}
        }
    }

    /// The middle of Logic mode for a C# behaviour: the script, with line
    /// numbers, and its mistakes marked.
    pub fn script_editor(&mut self, ui: &mut egui::Ui) {
        let Some(b) = self.logic.current() else {
            return;
        };
        let file = format!("{}.cs", b.class());
        let mut source = b.script.clone().unwrap_or_default();
        let mut bad: Vec<(u32, String)> = self
            .scripts
            .errors
            .iter()
            .filter(|e| e.file.as_deref() == Some(file.as_str()))
            .filter_map(|e| Some((e.line?, e.line())))
            .collect();
        if let Some((f, Some(l), words)) = &self.scripts.run_error
            && *f == file
        {
            bad.push((*l, words.clone()));
        }
        let warn = ui.visuals().warn_fg_color;
        if let Some((_, words)) = bad.first() {
            ui.label(RichText::new(words).color(warn));
        }
        let font = egui::TextStyle::Monospace.resolve(ui.style());
        let lines = source.split('\n').count().max(1);
        let weak = ui.visuals().weak_text_color();
        let mut gutter = LayoutJob::default();
        for n in 1..=lines {
            let marked = bad.iter().any(|(l, _)| *l as usize == n);
            let text = if n == lines {
                format!("{n:>4}")
            } else {
                format!("{n:>4}\n")
            };
            gutter.append(
                &text,
                0.0,
                egui::TextFormat {
                    font_id: font.clone(),
                    color: if marked { warn } else { weak },
                    ..Default::default()
                },
            );
        }
        let mut changed = false;
        egui::ScrollArea::both()
            .id_salt("csharp_editor")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.add_space(4.0);
                        ui.label(gutter);
                    });
                    changed = ui
                        .add(
                            egui::TextEdit::multiline(&mut source)
                                .code_editor()
                                .desired_width(f32::INFINITY)
                                .desired_rows(lines.max(30))
                                .lock_focus(true),
                        )
                        .note("The C# script. It runs when you press Play. docs/CSHARP.md lists what a behaviour can use.")
                        .changed();
                });
            });
        if changed && let Some(b) = self.logic.current_mut() {
            b.script = Some(source);
            let label = format!("Edited {}", b.name);
            self.logic.label(label);
            self.scripts.untrusted = false;
        }
    }

    /// The Inspector for a C# behaviour.
    pub fn script_inspector(&mut self, ui: &mut egui::Ui) {
        let Some(b) = self.logic.current() else {
            return;
        };
        let class = b.class();
        let file = format!("{class}.cs");
        let tweaks_set = b.tweaks.clone();
        let text = b.script.clone().unwrap_or_default();
        ui.label(
            RichText::new(format!("C# class {class}, in {file}"))
                .monospace()
                .weak(),
        );
        ui.add_space(6.0);

        let preparing = self.scripts.preparing.is_some();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!preparing, egui::Button::new("Check the script"))
                .disabled_note("The scripts are being built now. Wait until it says it is done.")
                .note("Builds the scene's C# scripts and lists any mistakes, without playing.")
                .clicked()
            {
                self.get_scripts_ready(false);
            }
            if ui
                .button("Copy the script")
                .note("Puts the script on the clipboard.")
                .clicked()
            {
                ui.ctx().copy_text(text.clone());
                self.message = "Copied the C# script.".into();
            }
        });
        if preparing {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Getting your C# ready.");
            });
        }
        if let Some(p) = &self.scripts.problem {
            ui.add_space(4.0);
            ui.label(RichText::new(p).color(ui.visuals().warn_fg_color));
            ui.hyperlink_to("Get the .NET 10 SDK", DOTNET_DOWNLOAD)
                .note("Microsoft's free download page. Pick the SDK for your computer.");
        }
        let mine: Vec<String> = self
            .scripts
            .errors
            .iter()
            .filter(|e| e.file.as_deref() == Some(file.as_str()) || e.file.is_none())
            .map(tf_csharp::BuildError::line)
            .collect();
        if !mine.is_empty() {
            ui.add_space(6.0);
            ui_kit::heading(ui, Kind::Look, &format!("Things to fix: {}", mine.len()));
            for m in mine.iter().take(8) {
                ui.label(m);
            }
        }

        ui.add_space(6.0);
        ui_kit::heading(ui, Kind::Shape, "Tweaks");
        let Some(info) = self.scripts.classes.get(&class).cloned() else {
            ui.label(
                RichText::new("Values marked [Tweak] in the script show here once it has been checked or played.")
                    .weak(),
            );
            return;
        };
        if info.tweaks.is_empty() {
            ui.label(RichText::new("This script has no [Tweak] values. Put [Tweak] before a field to change it here.").weak());
        }
        let mut set: Option<(String, Option<f32>)> = None;
        for t in &info.tweaks {
            let now = tweaks_set.get(&t.name).copied();
            ui.horizontal(|ui| {
                ui.label(&t.name);
                match t.kind.as_str() {
                    "yesno" => {
                        let mut on = now.unwrap_or(t.value) != 0.0;
                        let word = if on { "Yes" } else { "No" };
                        if ui.checkbox(&mut on, word).changed() {
                            set = Some((t.name.clone(), Some(if on { 1.0 } else { 0.0 })));
                        }
                    }
                    "text" => {
                        ui.label(RichText::new("set in the script").weak());
                    }
                    _ => {
                        let mut v = now.unwrap_or(t.value);
                        if ui
                            .add(egui::DragValue::new(&mut v).speed(0.1))
                            .note(
                                "Changes this value for this behaviour without editing the script.",
                            )
                            .changed()
                        {
                            set = Some((t.name.clone(), Some(v)));
                        }
                    }
                }
                if now.is_some()
                    && ui
                        .small_button("Reset")
                        .note("Goes back to the value in the script.")
                        .clicked()
                {
                    set = Some((t.name.clone(), None));
                }
            });
        }
        if let Some((name, v)) = set
            && let Some(b) = self.logic.current_mut()
        {
            match v {
                Some(v) => b.tweaks.insert(name.clone(), v),
                None => b.tweaks.remove(&name),
            };
            self.logic.label(format!("Changed {name}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::LayoutState;
    use crate::left_off::LeftOff;
    use crate::settings::Settings;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tf_logic::SCENE;

    fn editor() -> EditorApp {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tf_csharp_ui_{}_{}",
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

    #[test]
    fn adding_a_script_is_one_undoable_step_and_saved() {
        let mut a = editor();
        a.add_script(SCENE);
        a.flush_logic_edits();
        a.add_script(SCENE);
        a.flush_logic_edits();
        let list = &a.logic.behaviours[SCENE];
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].class(), "Script1");
        assert_eq!(list[1].class(), "Script2", "a new class name each time");
        assert!(!a.scripts.untrusted);

        let file = a.scene_file(None).unwrap();
        let mut b = editor();
        b.load_scene_file(&tf_csharp_file(&file));
        assert_eq!(b.logic.behaviours, a.logic.behaviours);
        assert!(b.scripts.untrusted, "scripts from a file wait for a yes");

        a.undo();
        assert_eq!(a.logic.behaviours[SCENE].len(), 1);
    }

    fn tf_csharp_file(f: &crate::project::SceneFile) -> crate::project::SceneFile {
        crate::project::SceneFile::from_bytes(&f.to_bytes()).unwrap()
    }

    #[test]
    fn scripts_from_a_file_ask_before_they_run() {
        let mut a = editor();
        a.add_script(SCENE);
        a.flush_logic_edits();
        let file = tf_csharp_file(&a.scene_file(None).unwrap());
        let mut b = editor();
        b.load_scene_file(&file);
        b.start_play();
        assert!(b.scripts.asking, "asks first");
        assert!(!b.playing());
        assert!(
            b.scripts.preparing.is_none(),
            "nothing is built before the yes"
        );
        // Play without them: the graphs run, the scripts don't.
        b.scripts.asking = false;
        b.begin_play(None);
        assert!(b.playing());
        assert_eq!(b.play.session.as_ref().unwrap().game.running_scripts(), 0);
    }

    #[test]
    fn a_build_mistake_opens_the_script() {
        let mut a = editor();
        a.add_script(SCENE);
        a.add_behaviour(SCENE);
        assert_eq!(a.logic.open, 1);
        a.took_scripts(
            Err(PrepareError::Build(vec![tf_csharp::BuildError {
                file: Some("Script1.cs".into()),
                line: Some(3),
                column: Some(1),
                code: "CS1002".into(),
                message: "; expected".into(),
            }])),
            true,
        );
        assert_eq!(a.logic.open, 0, "the script with the mistake is open");
        assert!(a.message.contains("line 3"), "{}", a.message);
        assert!(!a.playing());
    }

    #[test]
    fn a_graph_turns_into_csharp_and_back() {
        let mut a = editor();
        a.add_behaviour(SCENE);
        a.flush_logic_edits();
        a.graph_to_script();
        a.flush_logic_edits();
        let b = &a.logic.behaviours[SCENE][0];
        assert!(b.script.as_deref().unwrap().contains("WhenPlayStarts"));
        a.undo();
        assert!(a.logic.behaviours[SCENE][0].script.is_none());
    }

    /// With the .NET 10 SDK on this computer, Play builds and runs a script.
    #[test]
    fn play_runs_a_csharp_script() {
        if let Err(e) = tf_csharp::find_dotnet() {
            eprintln!("Skipping: {}", e.message());
            return;
        }
        let mut a = editor();
        a.add_script(SCENE);
        a.start_play();
        assert!(a.scripts.preparing.is_some());
        let ctx = egui::Context::default();
        let t = std::time::Instant::now();
        while a.scripts.preparing.is_some() && t.elapsed().as_secs() < 120 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            a.poll_scripts(&ctx);
        }
        assert!(a.playing(), "{}", a.message);
        assert!(a.message.contains("1 C# script running"), "{}", a.message);
        let s = a.play.session.as_mut().unwrap();
        s.game.step_once(&tf_play::Actions::default());
        assert_eq!(s.game.shown_text(), Some("Script1 is running"));
        assert!(
            a.scripts.classes["Script1"]
                .tweaks
                .iter()
                .any(|t| t.name == "speed")
        );
        a.stop_play(None);
    }
}
