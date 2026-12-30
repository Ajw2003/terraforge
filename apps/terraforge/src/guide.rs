//! Step-by-step guides for the jobs people do in TerraForge. A guide shows
//! every step as done, current or next, so the whole job never has to be
//! held in memory. Each step names one sign TerraForge can see (a mode
//! opened, a tool picked, a change made, a file saved...), so the step ticks
//! by itself when you do it, whichever way you do it.
//!
//! - [`list`]: every guide's words, grouped by what you make.
//! - [`paths`]: "What do you want to make?": guides chained into one goal.
//! - [`practice`]: scenes made ready for a guide.
//! - [`run`]: noticing steps, Show me where, starting and finishing.
//! - [`panel`]: the Guide tab: a running guide, the list and the picker.
//! - [`spot`]: the outline on the next thing to press.
//! - [`fixes`]: Show me how: a short walk from a check to its fix.
//!
//! How to write a guide: docs/GUIDES.md.

#[cfg(test)]
mod fix_tests;
pub mod fixes;
mod list;
mod panel;
pub mod paths;
pub mod pictures;
mod practice;
mod real;
mod run;
#[cfg(test)]
mod runthrough;
mod screen;
pub mod spot;
#[cfg(test)]
mod tests;
pub mod why;

pub use list::*;
pub use practice::add_coin_sound;
pub use run::GuideState;
pub use spot::{Point, Spot, Spotted};

use crate::app::{EditorApp, Tool};
use crate::layout::Mode;
use serde::{Deserialize, Serialize};

/// What a guide is about, for the grouped list in Help > Guides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    World,
    Models,
    Characters,
    Game,
    Pictures,
    Files,
    /// Sending work to Unity, Godot and other engines. Listed last, closed.
    Engines,
}

impl Group {
    pub const ALL: [Group; 7] = [
        Self::World,
        Self::Models,
        Self::Characters,
        Self::Game,
        Self::Pictures,
        Self::Files,
        Self::Engines,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::World => "Build a world",
            Self::Models => "Models, textures and materials",
            Self::Characters => "Characters and animation",
            Self::Game => "Make a game",
            Self::Pictures => "Looks, effects, sound and pictures",
            Self::Files => "Save, check and build your game",
            Self::Engines => "Take it to another engine",
        }
    }

    /// The Inspector section colour that means the same sort of thing.
    pub fn kind(self) -> crate::ui_kit::Kind {
        use crate::ui_kit::Kind;
        match self {
            Self::World => Kind::World,
            Self::Models => Kind::Shape,
            Self::Characters => Kind::Motion,
            Self::Game => Kind::Play,
            Self::Pictures => Kind::Look,
            Self::Files | Self::Engines => Kind::Files,
        }
    }
}

/// A part of the scene that a change can touch, as History records it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Ground,
    GroundPaint,
    Objects,
    Plants,
    Water,
    Weather,
    Look,
    Materials,
    MaterialUses,
    Textures,
    Library,
    Models,
    Painting,
    Physics,
    Logic,
    Biomes,
    Sound,
    Timeline,
    Effect,
    Characters,
    Selection,
    Clipboard,
    /// The game's screens (Menus and HUD).
    Screens,
    /// The performance budgets (Help > Performance).
    Budgets,
    /// The Build your game settings (name, icon, full screen).
    Build,
}

impl Part {
    /// Whether a History step that changed `c` touched this part.
    pub fn in_change(self, c: &crate::history::Changed) -> bool {
        match self {
            Self::Ground => c.heights,
            Self::GroundPaint => c.paint,
            Self::Objects => c.objects,
            Self::Plants => c.plants,
            Self::Water => c.water,
            Self::Weather => c.weather,
            Self::Look => c.look,
            Self::Materials => c.materials,
            Self::MaterialUses => c.material_uses,
            Self::Textures => c.textures,
            Self::Library => c.library,
            Self::Models => c.models,
            Self::Painting => c.painting,
            Self::Physics => c.physics,
            Self::Logic => c.logic,
            Self::Biomes => c.biomes,
            Self::Sound => c.sound,
            Self::Timeline => c.timeline,
            Self::Effect => c.effect,
            Self::Characters => c.characters,
            Self::Selection => c.selection,
            Self::Clipboard => c.clipboard,
            Self::Screens => c.ui,
            Self::Budgets => c.budgets,
            Self::Build => c.build,
        }
    }

    /// Plain words for the part, as in "when the plants change".
    pub fn words(self) -> &'static str {
        match self {
            Self::Ground => "the ground's shape",
            Self::GroundPaint => "the ground's paint",
            Self::Objects => "the placed objects",
            Self::Plants => "the plants",
            Self::Water => "the lakes and rivers",
            Self::Weather => "the sky and weather",
            Self::Look => "the scene's look",
            Self::Materials => "the materials",
            Self::MaterialUses => "what uses a material",
            Self::Textures => "the textures",
            Self::Library => "the Library",
            Self::Models => "the models",
            Self::Painting => "the painting",
            Self::Physics => "the physics settings",
            Self::Logic => "the game rules",
            Self::Biomes => "the biomes",
            Self::Sound => "the sound",
            Self::Timeline => "the Timeline",
            Self::Effect => "the effect",
            Self::Characters => "the character",
            Self::Selection => "what is picked",
            Self::Clipboard => "what Copy holds",
            Self::Screens => "the game's screens",
            Self::Budgets => "the performance budgets",
            Self::Build => "the build settings",
        }
    }
}

/// How TerraForge can tell that a step is done.
#[derive(Clone, Copy)]
pub enum Sign {
    /// TerraForge can't see this one: press Next step when it is done.
    You,
    /// This mode is open.
    Mode(Mode),
    /// This tool is picked.
    Tool(Tool),
    /// A change to this part of the scene since the step began, whose
    /// History line contains these words, ignoring capitals (any change
    /// when empty).
    Change(Part, &'static str),
    /// The bottom bar line changed to one that starts with these words,
    /// such as "Saved the scene to".
    Said(&'static str),
    /// Play mode is running.
    Playing,
    /// Anything else TerraForge can read. The words finish "TerraForge
    /// ticks this when ...".
    When(&'static str, fn(&EditorApp) -> bool),
}

impl Sign {
    /// The end of "TerraForge ticks this when ...", or None for [`Sign::You`].
    pub fn when(self) -> Option<String> {
        Some(match self {
            Self::You => return None,
            Self::Mode(m) => format!("{} is open", m.label()),
            Self::Tool(t) => format!("{} is picked", t.label()),
            Self::Change(part, _) => format!("{} change", part.words()),
            Self::Said(_) => "the bottom bar says it is done".into(),
            Self::Playing => "Play starts".into(),
            Self::When(words, _) => words.into(),
        })
    }
}

/// Where a step happens, for Show me where and the outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub mode: Mode,
    pub tool: Option<Tool>,
    /// The control to outline once the mode (and tool) are right. Without
    /// one, a mode step outlines the mode's tab and a tool step the tool.
    pub point: Option<Point>,
}

/// A step in a mode, with no tool to pick.
pub const fn at(mode: Mode) -> Option<Place> {
    Some(Place {
        mode,
        tool: None,
        point: None,
    })
}

/// A step that uses a tool of a mode.
pub const fn with(mode: Mode, tool: Tool) -> Option<Place> {
    Some(Place {
        mode,
        tool: Some(tool),
        point: None,
    })
}

/// A step in a mode that outlines one control, with these words in its tag.
pub const fn pointing(mode: Mode, spot: Spot, tag: &'static str) -> Option<Place> {
    Some(Place {
        mode,
        tool: None,
        point: Some(Point { spot, tag }),
    })
}

/// One step of a guide: a short name, what to do in plain words, how
/// TerraForge sees it done, and where it happens.
pub struct Step {
    pub name: &'static str,
    pub how: &'static str,
    pub sign: Sign,
    pub place: Option<Place>,
}

/// A scene made ready for a guide.
pub struct Practice {
    /// What it holds, in one sentence.
    pub what: &'static str,
    pub build: fn(&mut EditorApp),
}

/// A built-in guide.
pub struct GuideDef {
    pub id: &'static str,
    pub title: &'static str,
    /// One sentence on what the job produces.
    pub result: &'static str,
    pub group: Group,
    pub practice: Option<&'static Practice>,
    pub steps: &'static [Step],
}

/// A built-in guide, or a Show me how walk, by its id.
pub fn find(id: &str) -> Option<&'static GuideDef> {
    ALL.into_iter().chain(fixes::FIXES).find(|g| g.id == id)
}

/// Where a step stands relative to the current one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    /// Done, and TerraForge saw it happen.
    Seen,
    Done,
    Current,
    Next,
}

impl StepState {
    /// Shown next to the step, so the state never relies on colour alone.
    pub fn word(self) -> &'static str {
        match self {
            Self::Seen => "Done, seen",
            Self::Done => "Done",
            Self::Current => "Now",
            Self::Next => "Next",
        }
    }
}

/// What the scene was like when the current step began, so a step only
/// ticks for what happens after.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Since {
    /// The number of the newest History entry.
    pub history: u64,
    /// The bottom bar line.
    pub message: String,
}

/// A guide that is running, and which step it is on. Saved in the
/// "where you left off" note so it can be picked up later.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningGuide {
    pub id: String,
    pub step: usize,
    /// The path ("What do you want to make?") this guide is part of.
    #[serde(default)]
    pub path: Option<String>,
    /// Steps TerraForge saw done.
    #[serde(default)]
    pub seen: Vec<usize>,
    #[serde(skip)]
    pub since: Since,
    /// Back was pressed: the current step waits for Next step, so it
    /// doesn't tick again straight away.
    #[serde(skip)]
    pub held: bool,
    /// A Show me how walk's names, such as ("name", "Score"), filled into
    /// its words wherever `{name}` appears.
    #[serde(default)]
    pub words: Vec<(String, String)>,
    /// The check a Show me how walk fixes, and where to go back to. Not
    /// saved: a walk is about the scene open now.
    #[serde(skip)]
    pub fix: Option<fixes::FixTarget>,
}

impl RunningGuide {
    pub fn start(def: &GuideDef) -> Self {
        Self {
            id: def.id.into(),
            step: 0,
            path: None,
            seen: Vec::new(),
            since: Since::default(),
            held: false,
            words: Vec::new(),
            fix: None,
        }
    }

    pub fn def(&self) -> Option<&'static GuideDef> {
        find(&self.id)
    }

    pub fn state_of(&self, index: usize) -> StepState {
        match index.cmp(&self.step) {
            std::cmp::Ordering::Less if self.seen.contains(&index) => StepState::Seen,
            std::cmp::Ordering::Less => StepState::Done,
            std::cmp::Ordering::Equal => StepState::Current,
            std::cmp::Ordering::Greater => StepState::Next,
        }
    }

    pub fn is_last_step(&self) -> bool {
        self.def().is_some_and(|d| self.step + 1 >= d.steps.len())
    }

    /// Move to the next step. Returns false when the guide is finished.
    pub fn next(&mut self) -> bool {
        if self.is_last_step() {
            return false;
        }
        self.step += 1;
        self.held = false;
        true
    }

    pub fn back(&mut self) {
        self.step = self.step.saturating_sub(1);
        self.seen.retain(|&i| i < self.step);
        self.held = true;
    }

    /// The step on now.
    pub fn current(&self) -> Option<&'static Step> {
        self.def().and_then(|d| d.steps.get(self.step))
    }
}
