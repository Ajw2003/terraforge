//! Step-by-step guides for long jobs. A guide shows every step as done,
//! current or next, so the whole job never has to be held in memory.

use serde::{Deserialize, Serialize};

/// One step of a guide: a short name and what to do, in plain words.
pub struct Step {
    pub name: &'static str,
    pub how: &'static str,
}

/// A built-in guide.
pub struct GuideDef {
    pub id: &'static str,
    pub title: &'static str,
    /// One sentence on what the job produces.
    pub result: &'static str,
    pub steps: &'static [Step],
}

pub const NEW_TERRAIN: GuideDef = GuideDef {
    id: "new_terrain",
    title: "Make a new terrain",
    result: "A shaped terrain, saved as a heightmap that Unity can read.",
    steps: &[
        Step {
            name: "Choose the size",
            how: "In the Inspector, set Detail to Full in Settings to pick the number of points, or keep the current size.",
        },
        Step {
            name: "Start flat or with hills",
            how: "In the Inspector, press New flat terrain or New hilly terrain. Check the preview, then press Apply. You can undo this.",
        },
        Step {
            name: "Shape the ground",
            how: "Pick Sculpt ground in the Tool shelf. Use Raise and Lower for shape, then Smooth to soften it. Hold the left mouse button over the ground.",
        },
        Step {
            name: "Export for Unity",
            how: "Press Export terrain for Unity in the Inspector or the File menu. The bottom bar then says where the files went, and unity-import.txt in that folder has the Unity settings.",
        },
    ],
};

pub const GAME_PROP: GuideDef = GuideDef {
    id: "game_prop",
    title: "Make a game prop",
    result: "A low-poly model with a UV map and materials, saved as an .fbx file that Unity opens on its own.",
    steps: &[
        Step {
            name: "Start from a shape",
            how: "Pick Model at the top. In the Inspector, choose a shape under Add a shape (a cube is a good start for most props) and press Add.",
        },
        Step {
            name: "Edit the shape",
            how: "Press Edit shape (Tab). Pick faces with the Select tool, then use Extrude, Inset, Bevel and Loop cut in the Inspector. Each one shows a preview: set the amount, then press Apply.",
        },
        Step {
            name: "Mirror and round off",
            how: "Back in Whole models, add a Mirror modifier to build one half only, and a Bevel modifier for soft edges. Modifiers change nothing until you apply them.",
        },
        Step {
            name: "Give it materials",
            how: "Add a material slot per colour or texture. In Edit shape, pick faces and press Give picked faces this material.",
        },
        Step {
            name: "Lay out the UV map",
            how: "In Edit shape, press Smart project, or mark seams on edges and press Unwrap. The UV map square shows the result and how much it stretches.",
        },
        Step {
            name: "Check and export",
            how: "Press Check this model and fix what it finds. Then press Export for Unity (.fbx). It is centred at 0 0 0 in the file. The bottom bar says where it went; drag it into Unity's Assets.",
        },
    ],
};

pub const SHORT_SHOT: GuideDef = GuideDef {
    id: "short_shot",
    title: "Make a short shot",
    result: "A video of the shot, and a timeline file Unity can rebuild as a Timeline.",
    steps: &[
        Step {
            name: "Go to Animate mode",
            how: "Press Animate in the top bar. The Timeline appears at the bottom with play controls and tracks.",
        },
        Step {
            name: "Start with a preset",
            how: "In the Inspector, press Slow push in, Turn around the middle or Character walks across. You can undo it.",
        },
        Step {
            name: "Watch it",
            how: "Press Play or Space. Pick Shot camera at the top of the Timeline to see what the movie shows.",
        },
        Step {
            name: "Change the camera",
            how: "Move the play head, fly the view where you want it, then press Key camera (K). Pick a key to choose how it moves, such as Smooth start and stop.",
        },
        Step {
            name: "Render the movie",
            how: "In the Inspector under Render out, pick a size and Video, then press Render movie. The bottom bar says where the file went.",
        },
        Step {
            name: "Export for Unity",
            how: "Press Export timeline for Unity in the Inspector. The folder holds timeline.json and the character.",
        },
    ],
};

pub const BIOMES: GuideDef = GuideDef {
    id: "biomes",
    title: "Fill a world with biomes",
    result: "Ground covered with plants, objects and paint that fit its height, slope and water, and that follow it when you sculpt.",
    steps: &[
        Step {
            name: "Open the Biomes tool",
            how: "Pick Paint and Scatter at the top, then Biomes in the Tool shelf (key 7).",
        },
        Step {
            name: "Add biomes",
            how: "In the Inspector under Ready-made biomes, press Add for each biome you want, such as Lake shore and Meadow valley. The one higher in the list wins where two fit. You can undo each one.",
        },
        Step {
            name: "Say where and what",
            how: "Pick a biome in the list. Under Where it grows, tick height, slope, wetness or distance from water and set from and to. Under What it places, change or add plants, objects and paint.",
        },
        Step {
            name: "Preview and apply",
            how: "Press Preview the biomes. Blue shows what they add, and the Inspector says how much. Press Apply (Enter) to keep it or Cancel (Esc). Ctrl+Z undoes it in one step.",
        },
        Step {
            name: "Sculpt and keep it right",
            how: "With Keep biomes up to date on, sculpting or changing water runs the biomes again where the ground changed. What you painted, moved or deleted by hand stays.",
        },
    ],
};

pub const SCENE_SOUND: GuideDef = GuideDef {
    id: "scene_sound",
    title: "Add sound to a scene",
    result: "A scene with a placed sound, weather sound, and a sound on the Timeline that goes into movies.",
    steps: &[
        Step {
            name: "Add a sound",
            how: "Press Model in the top bar, then Add a sound... in the Inspector and pick a WAV, OGG, MP3 or FLAC file. It appears in front of the camera. You can undo it.",
        },
        Step {
            name: "Move it",
            how: "With the sound picked, choose the Move tool (W) and drag the arrows in the 3D view. Each drag is one undo step.",
        },
        Step {
            name: "Set how far it reaches",
            how: "In the Inspector, set Full volume within and Silent beyond. The two rings in the 3D view show them. Press Play to hear it.",
        },
        Step {
            name: "Turn on weather sound",
            how: "Press Sky and Weather in the top bar and open the Sound section. Weather sound follows rain, wind, nearby water and the time of day.",
        },
        Step {
            name: "Put a sound on the Timeline",
            how: "Press Animate, add a Sound track in the Inspector, then press Add a sound file... with the play head where it should start. Render movie puts the sound into the MP4.",
        },
    ],
};

pub const MAKE_A_SOUND: GuideDef = GuideDef {
    id: "make_a_sound",
    title: "Make a sound",
    result: "A short game sound saved as a WAV file in the Library, ready for a placed sound or the Timeline.",
    steps: &[
        Step {
            name: "Pick a preset",
            how: "Press Sound in the top bar, then a preset such as Jump or Pickup in the Inspector. It plays straight away. You can undo it.",
        },
        Step {
            name: "Change two sliders",
            how: "Drag Pitch and Fade out. The sound plays again when you let go of a slider.",
        },
        Step {
            name: "Vary it",
            how: "Press Vary for a sound that is nearly the same, or Randomise for a new one of the same kind. Ctrl+Z goes back.",
        },
        Step {
            name: "Save it to the Library",
            how: "Type a name under Save and press Save to Library. It is listed in the Library on the left.",
        },
        Step {
            name: "Use it in the scene",
            how: "In Model mode, press Add a Library sound in the Inspector, or add it to a Sound track in Animate mode.",
        },
    ],
};

pub const GAME_UI: GuideDef = GuideDef {
    id: "game_ui",
    title: "Make a main menu and a HUD",
    result: "A main menu that waits for Play, and a score in the corner that a Logic graph keeps up to date, on every screen size.",
    steps: &[
        Step {
            name: "Add the ready-made screens",
            how: "Press Menus and HUD in the top bar. In the list on the left, press Add a ready-made screen and pick Main menu, then do the same for HUD. You can undo each one.",
        },
        Step {
            name: "Name your game",
            how: "Open Main menu, click the title on the canvas and type your game's name under What it says in the Inspector.",
        },
        Step {
            name: "Look at it on other screens",
            how: "Pick Phone on its side and Ultra-wide in Look at it on, above the canvas. Everything stays in its corner. Checks in the Inspector says if any text gets too small.",
        },
        Step {
            name: "Keep the score",
            how: "In Logic mode, add When play starts, then Set variable named Score. Add a When a button is pressed box named Play to start your game's rules if you like. The HUD's Score: {Score} shows it.",
        },
        Step {
            name: "Play it",
            how: "Press Play (F5). The main menu shows over the waiting game: press Play on it, or use the arrow keys and Enter. Quit stops playing.",
        },
        Step {
            name: "Export it",
            how: "File > Export game UI for Godot and Unity writes Godot scenes and the files the Unity companion builds a Canvas from, in exports/game_ui.",
        },
    ],
};

pub const CHECK_PERFORMANCE: GuideDef = GuideDef {
    id: "check_performance",
    title: "Check your scene fits a phone",
    result: "Lights that show whether the view fits a phone, one change made from the advice, and a budget of your own.",
    steps: &[
        Step {
            name: "Open Performance",
            how: "Press Ctrl+Shift+P, or Help > Performance. It opens at the top of the right column. The small light next to Notices in the bottom bar opens it too.",
        },
        Step {
            name: "Pick Phone",
            how: "Press Phone next to Will this view fit on. Picking a target goes in the undo list, so Ctrl+Z picks the one before.",
        },
        Step {
            name: "Read the lights",
            how: "Each count has a light and a word: Fine, Close or Over. Hover a count to see what it means. Move the camera: the counts follow what a game camera there would see.",
        },
        Step {
            name: "Follow one piece of advice",
            how: "When a light says Over, the box under it names the biggest causes and what to do. Do one, for example pick Far scenery detail levels for the first model in Scene mode, Prepare models, and watch the light change. Ctrl+Z puts it back.",
        },
        Step {
            name: "Change a budget",
            how: "Open Change the budgets and drag one number. The lights move with it. Ctrl+Z undoes it, and Reset to the starting numbers puts every number back.",
        },
    ],
};

/// Every guide, in the order the Help menu lists them.
pub const ALL: [&GuideDef; 8] = [
    &NEW_TERRAIN,
    &CHECK_PERFORMANCE,
    &GAME_PROP,
    &SHORT_SHOT,
    &BIOMES,
    &SCENE_SOUND,
    &MAKE_A_SOUND,
    &GAME_UI,
];

pub fn find(id: &str) -> Option<&'static GuideDef> {
    ALL.into_iter().find(|g| g.id == id)
}

/// Where a step stands relative to the current one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Done,
    Current,
    Next,
}

impl StepState {
    /// Shown next to the step, so the state never relies on colour alone.
    pub fn word(self) -> &'static str {
        match self {
            Self::Done => "Done",
            Self::Current => "Now",
            Self::Next => "Next",
        }
    }
}

/// A guide that is running, and which step it is on. Saved in the
/// "where you left off" note so it can be picked up later.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningGuide {
    pub id: String,
    pub step: usize,
}

impl RunningGuide {
    pub fn start(def: &GuideDef) -> Self {
        Self {
            id: def.id.into(),
            step: 0,
        }
    }

    pub fn def(&self) -> Option<&'static GuideDef> {
        find(&self.id)
    }

    pub fn state_of(&self, index: usize) -> StepState {
        match index.cmp(&self.step) {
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
        true
    }

    pub fn back(&mut self) {
        self.step = self.step.saturating_sub(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_marked_done_now_and_next() {
        let mut g = RunningGuide::start(&NEW_TERRAIN);
        assert!(g.next());
        assert_eq!(g.state_of(0), StepState::Done);
        assert_eq!(g.state_of(1), StepState::Current);
        assert_eq!(g.state_of(2), StepState::Next);
    }

    #[test]
    fn next_stops_at_the_last_step() {
        let mut g = RunningGuide::start(&NEW_TERRAIN);
        let last = NEW_TERRAIN.steps.len() - 1;
        for _ in 0..last {
            assert!(g.next());
        }
        assert!(g.is_last_step());
        assert!(!g.next());
        assert_eq!(g.step, last);
    }

    #[test]
    fn back_never_goes_below_the_first_step() {
        let mut g = RunningGuide::start(&NEW_TERRAIN);
        g.back();
        assert_eq!(g.step, 0);
    }

    #[test]
    fn unknown_guide_is_not_found() {
        assert!(find("no_such_guide").is_none());
        assert!(find("new_terrain").is_some());
    }
}
