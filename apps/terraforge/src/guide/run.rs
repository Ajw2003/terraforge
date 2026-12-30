//! Running a guide: starting it, noticing when the current step is done,
//! Show me where, practice scenes, and going on through a path.

use super::paths::{self, PathDef};
use super::{GuideDef, RunningGuide, Sign, Since};
use crate::app::EditorApp;

/// What the Guide tab shows besides a running guide.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuideState {
    /// "What do you want to make?": shown the first time TerraForge opens
    /// and from the Help menu.
    pub picker_open: bool,
    /// Help > Guides: every guide, grouped.
    pub list_open: bool,
    /// The Guide column folded to a strip at the right edge.
    pub hidden: bool,
    /// The step's picture open big over the 3D view.
    pub big_picture: bool,
}

impl EditorApp {
    /// Start a guide on its own (not part of a path).
    pub fn start_guide(&mut self, def: &GuideDef) {
        self.guide = Some(RunningGuide::start(def));
        // Show its steps, also when Performance or Build was the tab on
        // show (a path goes on from Play-test to Build your game).
        self.help.tab = crate::help::HelpTab::Guide;
        self.guides.picker_open = false;
        self.guides.list_open = false;
        self.guides.hidden = false;
        self.message = format!(
            "Started the guide: {}. Its steps are in the Guide column on the right.",
            def.title
        );
        self.begin_step();
    }

    /// File > Open an example game: Coin hunt, finished, with the guide
    /// that walks through how it works.
    pub fn open_example_game(&mut self) {
        // The File menu works while playing: stop first, or play keeps the old scene.
        self.stop_play(None);
        self.start_guide(&super::LOOK_INSIDE);
        self.open_practice();
        self.message = "Opened Coin hunt, a finished game. Your own scenes are kept. Press Play to try it, then follow the guide on the right to see how it works.".into();
    }

    /// Start the first guide of a path.
    pub fn start_path(&mut self, path: &PathDef) {
        let Some(first) = path.guides.first() else {
            return;
        };
        self.start_guide(first);
        if let Some(g) = &mut self.guide {
            g.path = Some(path.id.into());
        }
        self.message = format!(
            "Started \"{}\": guide 1 of {}, {}. Its steps are in the Guide column on the right.",
            path.title,
            path.guides.len(),
            first.title
        );
        self.begin_step();
    }

    /// Remember the scene as it is, so the current step ticks only for
    /// what happens from now on.
    fn begin_step(&mut self) {
        let since = Since {
            history: self.history.newest_id(),
            message: self.message.clone(),
        };
        if let Some(g) = &mut self.guide {
            g.since = since;
        }
    }

    /// Whether the sign of a step shows since the step began.
    pub fn sign_seen(&self, sign: Sign, since: &Since) -> bool {
        match sign {
            Sign::You => false,
            Sign::Mode(m) => self.mode == m,
            Sign::Tool(t) => self.tool == t && self.mode.tools().contains(&t),
            Sign::Change(part, words) => {
                let words = words.to_lowercase();
                self.history
                    .changes_after(since.history)
                    .any(|(label, c)| part.in_change(&c) && label.to_lowercase().contains(&words))
            }
            Sign::Said(start) => self.message != since.message && self.message.starts_with(start),
            Sign::Playing => self.playing(),
            Sign::When(_, seen) => seen(self),
        }
    }

    /// Once a frame: tick the current step when its sign shows.
    pub fn guide_tick(&mut self) {
        let Some(g) = &mut self.guide else {
            return;
        };
        // A scene was opened or started: History begins again.
        if self.history.newest_id() < g.since.history {
            g.since.history = self.history.newest_id();
        }
        let Some(g) = &self.guide else {
            return;
        };
        if g.held {
            return;
        }
        let Some(step) = g.current() else {
            return;
        };
        if !self.sign_seen(step.sign, &g.since) {
            return;
        }
        if let Some(g) = &mut self.guide {
            let i = g.step;
            if !g.seen.contains(&i) {
                g.seen.push(i);
            }
        }
        self.guide_next();
    }

    /// Next step, or Finish on the last one.
    pub fn guide_next(&mut self) {
        let Some(g) = &mut self.guide else {
            return;
        };
        if g.next() {
            self.begin_step();
            return;
        }
        self.guide_finished();
    }

    /// Whether the running guide's current step is done in `mode`.
    pub fn guide_step_in(&self, mode: crate::layout::Mode) -> bool {
        self.guide
            .as_ref()
            .and_then(RunningGuide::current)
            .and_then(|s| {
                s.place.map(|p| p.mode).or(match s.sign {
                    Sign::Mode(m) => Some(m),
                    _ => None,
                })
            })
            == Some(mode)
    }

    pub fn guide_back(&mut self) {
        if let Some(g) = &mut self.guide {
            g.back();
        }
        self.begin_step();
    }

    pub fn guide_stop(&mut self) {
        if let Some(g) = &self.guide
            && let Some(def) = g.def()
        {
            self.message = format!("Stopped the guide: {}.", g.fill(def.title));
        }
        self.guide = None;
    }

    /// The last step is done: start the next guide of the path, if any.
    fn guide_finished(&mut self) {
        let Some(g) = self.guide.take() else {
            return;
        };
        let title = g.fill(g.def().map_or("", |d| d.title));
        if g.fix.is_some() {
            let left = self.game_ui_issues().len();
            self.message = match left {
                0 => format!("Finished: {title}. Nothing left to check."),
                1 => format!("Finished: {title}. 1 thing left to check."),
                n => format!("Finished: {title}. {n} things left to check."),
            };
            return;
        }
        let Some(path) = g.path.as_deref().and_then(paths::find) else {
            self.message = format!("Finished the guide: {title}.");
            return;
        };
        let at = path.guides.iter().position(|d| d.id == g.id);
        match at.and_then(|i| path.guides.get(i + 1).map(|d| (i + 1, d))) {
            Some((i, next)) => {
                self.start_guide(next);
                if let Some(n) = &mut self.guide {
                    n.path = Some(path.id.into());
                }
                self.message = format!(
                    "Finished {title}. Next in \"{}\": guide {} of {}, {}.",
                    path.title,
                    i + 1,
                    path.guides.len(),
                    next.title
                );
                self.begin_step();
            }
            None => {
                self.message = format!(
                    "Finished {title}, the last guide in \"{}\". Well done.",
                    path.title
                );
            }
        }
    }

    /// Go to the mode and tool the current step needs. The step itself is
    /// left to you.
    pub fn show_me_where(&mut self) {
        let Some(step) = self.guide.as_ref().and_then(RunningGuide::current) else {
            return;
        };
        let place = step.place.or(match step.sign {
            Sign::Mode(m) => super::at(m),
            _ => None,
        });
        let Some(place) = place else {
            return;
        };
        if self.playing() {
            return;
        }
        if place.point.map(|p| p.spot) == Some(super::Spot::Named(super::fixes::TAKE_ME_BACK)) {
            self.take_me_back();
            return;
        }
        self.set_mode(place.mode);
        if let Some(tool) = place.tool
            && place.mode.tools().contains(&tool)
        {
            self.tool = tool;
        }
        self.message = match place.tool {
            Some(tool) => format!(
                "Here: {} mode, with {} picked in the Tool shelf.",
                place.mode.label(),
                tool.label()
            ),
            None => format!("Here: {} mode.", place.mode.label()),
        };
    }

    /// Open the practice scene of the running guide. Unsaved changes to
    /// the scene that was open go to its autosave first, as File > New
    /// scene does.
    pub fn open_practice(&mut self) {
        let Some(def) = self.guide.as_ref().and_then(RunningGuide::def) else {
            return;
        };
        let Some(practice) = def.practice else {
            return;
        };
        self.new_scene();
        let kept = std::mem::take(&mut self.message);
        (practice.build)(self);
        self.message = if kept.contains("autosave") || kept.contains(".tfscene") {
            format!(
                "Opened the practice scene for {}. {}",
                def.title,
                kept.trim_start_matches("Started a new scene. ")
            )
        } else {
            format!("Opened the practice scene for {}.", def.title)
        };
        self.begin_step();
    }
}
