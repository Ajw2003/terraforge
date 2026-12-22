//! Levels: Load scene plays another scene file in place of the one playing,
//! as Unity's `SceneManager.LoadScene`. In the editor the open scene is
//! kept aside, with its history, and Stop puts it back; a built game carries
//! its levels inside its game file.

use std::path::PathBuf;

use crate::app::EditorApp;
use crate::project::SceneFile;

/// Inside a game file: each level's scene file, by name.
const LEVELS: &str = "build/levels/";
/// The scene files' extension.
const EXTENSION: &str = "tfscene";

impl EditorApp {
    /// The folder levels are found in: the saved scene's.
    fn levels_folder(&self) -> Option<PathBuf> {
        self.project
            .path
            .as_ref()
            .and_then(|p| p.parent().map(PathBuf::from))
    }

    /// The scene files beside this one, by name, for Load scene's picker.
    pub fn level_names(&self) -> Vec<String> {
        let Some(dir) = self.levels_folder() else {
            return Vec::new();
        };
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == EXTENSION))
            .filter_map(|p| Some(p.file_stem()?.to_string_lossy().into_owned()))
            .collect();
        names.sort();
        names
    }

    /// The name of the scene playing, for Scene name.
    pub fn playing_scene_name(&self) -> String {
        if let Some(l) = &self.play.level {
            return l.clone();
        }
        match &self.game {
            Some(g) if !g.info.scene.is_empty() => g.info.scene.clone(),
            _ => self.project.name(),
        }
    }

    /// The scene file a Load scene names.
    fn level_file(&self, name: &str) -> Result<SceneFile, String> {
        if let Some(g) = &self.game {
            let file = SceneFile::read(&g.file)?;
            if name == g.info.scene {
                return Ok(file);
            }
            return match file.get(&format!("{LEVELS}{name}.{EXTENSION}")) {
                Some(b) => SceneFile::from_bytes(b),
                None => Err(format!("the game has no scene named {name}")),
            };
        }
        let home = self
            .play
            .home
            .as_ref()
            .map_or_else(|| self.project.name(), |_| self.play.home_name.clone());
        if name == home {
            // The scene being worked on, as it is now, saved or not.
            return match &self.play.home {
                Some((h, _)) => Ok(h.file().clone()),
                None => self.scene_file(None),
            };
        }
        let Some(dir) = self.levels_folder() else {
            return Err(format!(
                "there is no scene named {name}: save this scene, and keep your levels in the same folder"
            ));
        };
        let path = dir.join(format!("{name}.{EXTENSION}"));
        if !path.exists() {
            return Err(format!(
                "there is no scene named {name} beside this one ({})",
                path.display()
            ));
        }
        SceneFile::read(&path)
    }

    /// Load scene: play the scene `name` from its start in place of the one
    /// playing. Saved values stay, as in Unity; everything else starts as
    /// that scene has it.
    pub fn load_level(&mut self, name: &str, ctx: Option<&eframe::egui::Context>) {
        let level = match self.level_file(name) {
            Ok(f) => f,
            Err(e) => {
                self.stop_play(ctx);
                let text = format!("A Load scene box stopped playing: {e}.");
                self.notices.push(text.clone());
                self.message = text;
                return;
            }
        };
        let Some(mut s) = self.play.session.take() else {
            return;
        };
        if let Some(m) = s.keep_saved() {
            self.notices.push(m);
        }
        self.stop_rule_sounds(&s);
        let camera = s.editor_camera;
        if self.play.home.is_none() {
            self.play.home_name = self.project.name();
            match self.take_home() {
                Ok(h) => self.play.home = Some((h, camera)),
                Err(e) => {
                    let text =
                        format!("Load scene couldn't keep your scene aside, so play stopped: {e}.");
                    self.camera = camera;
                    self.notices.push(text.clone());
                    self.message = text;
                    return;
                }
            }
        }
        let problems = self.load_scene_file(&level);
        self.notices.extend(problems);
        self.play.level = Some(name.to_owned());
        self.start_play();
    }

    /// After Stop: the scene the editor had open goes back, if levels played.
    pub(crate) fn put_levels_away(&mut self) {
        self.play.level = None;
        if let Some((home, camera)) = self.play.home.take() {
            let problems = self.put_home_back(home);
            self.notices.extend(problems);
            self.camera = camera;
        }
    }

    /// For Build game: every scene Load scene can reach, from this one and
    /// from each other, put inside the game file. An error names a scene
    /// that isn't there.
    pub fn bundle_levels(&self, file: &mut SceneFile) -> Result<(), String> {
        let home = self.project.name();
        let mut todo: Vec<String> = level_names_in(&self.logic.behaviours);
        let mut done = vec![home.clone()];
        while let Some(name) = todo.pop() {
            if done.contains(&name) {
                continue;
            }
            done.push(name.clone());
            let level = self.level_file(&name)?;
            if let Some(b) = level
                .get("logic/behaviours.json")
                .and_then(|b| serde_json::from_slice::<tf_logic::Behaviours>(b).ok())
            {
                if crate::csharp_ui::has_scripts(&b) {
                    // shortcut: one scripts program per game; build each level's when levels with scripts are wanted.
                    return Err(format!(
                        "the level {name} has C# scripts, and only the first scene's scripts go into a built game so far"
                    ));
                }
                todo.extend(level_names_in(&b));
            }
            file.put(format!("{LEVELS}{name}.{EXTENSION}"), level.to_bytes());
        }
        Ok(())
    }
}

/// The scenes the Load scene boxes in these rules name.
fn level_names_in(behaviours: &tf_logic::Behaviours) -> Vec<String> {
    behaviours
        .values()
        .flatten()
        .flat_map(|b| b.graph.nodes())
        .filter(|n| n.kind.op == tf_logic::Op::LoadScene)
        .map(|n| n.kind.name.trim().to_owned())
        .filter(|n| !n.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::app::EditorApp;
    use tf_logic::{Behaviour, LogicNode, Op, Value};
    use tf_play::Actions;

    fn editor(dir: &std::path::Path) -> EditorApp {
        EditorApp::start(
            dir.to_owned(),
            Default::default(),
            Default::default(),
            Default::default(),
            None,
        )
    }

    /// Scene rules: when play starts, show `text`, then Load scene `next`.
    fn rules(text: &str, next: Option<&str>) -> tf_logic::Behaviours {
        let mut b = Behaviour::new("Level");
        let start = b.graph.add(LogicNode::new(Op::PlayStarts), [0.0, 0.0]);
        let mut show = LogicNode::new(Op::ShowText);
        show.values[1] = Some(Value::Text(text.into()));
        let show = b.graph.add(show, [0.0, 0.0]);
        let link = |b: &mut Behaviour, x, y| {
            b.graph
                .connect(
                    tf_graph::OutPin { node: x, pin: 0 },
                    tf_graph::InPin { node: y, pin: 0 },
                )
                .unwrap();
        };
        link(&mut b, start, show);
        if let Some(n) = next {
            let mut load = LogicNode::new(Op::LoadScene);
            load.name = n.into();
            let load = b.graph.add(load, [0.0, 0.0]);
            link(&mut b, show, load);
        }
        [(tf_logic::SCENE.to_owned(), vec![b])].into()
    }

    fn step(a: &mut EditorApp) -> Option<String> {
        let s = a.play.session.as_mut().expect("playing");
        s.game.step_once(&Actions::default());
        assert!(s.game.error().is_none(), "{:?}", s.game.error());
        s.game.take_scene_request()
    }

    fn two_levels(name: &str) -> (std::path::PathBuf, EditorApp) {
        let dir = std::env::temp_dir().join(format!("tf_levels_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = editor(&dir);
        a.logic.behaviours = rules("Level 2", None);
        assert!(a.save_scene_to(&dir.join("Level2.tfscene")));
        a.new_scene();
        a.logic.behaviours = rules("Level 1", Some("Level2"));
        assert!(a.save_scene_to(&dir.join("Level1.tfscene")));
        (dir, a)
    }

    #[test]
    fn load_scene_plays_the_next_level_and_stop_brings_the_scene_back() {
        let (dir, mut a) = two_levels("editor");
        let mine = a.logic.behaviours.clone();
        a.start_play();
        // Play first puts the rules' edits in History.
        let state = a.history.state();
        let next = step(&mut a).expect("Load scene asked");
        assert_eq!(next, "Level2");
        a.load_level(&next, None);
        assert!(a.playing(), "{}", a.message);
        assert_eq!(a.playing_scene_name(), "Level2");
        assert_eq!(a.logic.behaviours, rules("Level 2", None));
        assert_eq!(step(&mut a), None);
        let s = a.play.session.as_ref().unwrap();
        assert_eq!(s.game.shown_text(), Some("Level 2"));
        // The level can't be saved over the scene.
        assert!(!a.save_scene_to(&dir.join("Level1.tfscene")));
        a.stop_play(None);
        assert_eq!(a.logic.behaviours, mine, "the scene is back");
        assert_eq!(a.history.state(), state);
        assert_eq!(a.playing_scene_name(), "Level1");
        assert!(a.save_scene_to(&dir.join("Level1.tfscene")));
        // A scene that isn't there stops play and says so.
        a.start_play();
        a.load_level("Level9", None);
        assert!(!a.playing());
        assert!(a.message.contains("no scene named Level9"), "{}", a.message);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_built_game_carries_its_levels() {
        let (dir, mut a) = two_levels("built");
        let bytes = a.game_file_bytes(None).unwrap();
        let game = dir.join("game");
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(game.join(crate::build_game::GAME_FILE), bytes).unwrap();
        let mut g = EditorApp::for_game(&game);
        assert!(g.playing(), "{:?}", g.notices);
        assert_eq!(g.playing_scene_name(), "Level1");
        let next = step(&mut g).expect("Load scene asked");
        g.load_level(&next, None);
        assert!(g.playing(), "{}", g.message);
        assert_eq!(g.playing_scene_name(), "Level2");
        assert_eq!(step(&mut g), None);
        let s = g.play.session.as_ref().unwrap();
        assert_eq!(s.game.shown_text(), Some("Level 2"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
