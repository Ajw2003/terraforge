//! Show me how: a short walk from one of Menus and HUD's Things to check to
//! its fix. A walk is a guide like any other (same panel, same ticking
//! steps, Back, Next step and Stop guide), with the names from the check
//! filled into its words: `{name}` becomes Score, `{element}` the element's
//! name, and so on. Its steps tick from what TerraForge can see now, so a
//! step that is already done ticks straight away.
//!
//! Walks aren't in Help > Guides or the paths: each one starts from its
//! check. docs/GUIDES.md says how to add one.

use super::{Group, GuideDef, Sign, Spot, Step, pointing};
use crate::app::EditorApp;
use crate::layout::Mode;
use tf_logic::Op;
use tf_logic::SCENE;
use tf_ui::{ElementId, Issue, IssueKind};

/// The check a walk fixes, and where Take me back goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixTarget {
    /// The screen the check is on (an index into the game's screens).
    pub screen: usize,
    pub element: Option<ElementId>,
    pub kind: IssueKind,
}

// ---- The walk for a variable nothing sets ----------------------------------

fn in_logic_with_rules(a: &EditorApp) -> bool {
    a.mode == Mode::Logic && a.logic.current().is_some_and(|b| b.script.is_none())
}

/// A Set variable box was added since this step began, or the open rules
/// already have one named for this walk.
fn has_set_box(a: &EditorApp) -> bool {
    let name = a.guide_word("name").to_lowercase();
    let named_here = a.logic.current().is_some_and(|b| {
        b.graph
            .nodes()
            .iter()
            .any(|n| n.kind.op == Op::SetVariable && n.kind.name.trim().to_lowercase() == name)
    });
    let added = format!("added {}", Op::SetVariable.word().title).to_lowercase();
    named_here
        || a.guide.as_ref().is_some_and(|g| {
            a.history
                .changes_after(g.since.history)
                .any(|(label, c)| c.logic && label.to_lowercase() == added)
        })
}

/// Every box that sets the walk's variable, in any rules.
fn set_boxes(a: &EditorApp) -> impl Iterator<Item = bool> + '_ {
    let name = a.guide_word("name").to_lowercase();
    a.logic.behaviours.values().flatten().flat_map(move |b| {
        let name = name.clone();
        b.graph
            .nodes()
            .iter()
            .filter(move |n| {
                matches!(n.kind.op, Op::SetVariable | Op::ChangeVariable)
                    && n.kind.name.trim().to_lowercase() == name
            })
            .map(|n| {
                b.graph
                    .source(tf_graph::InPin { node: n.id, pin: 0 })
                    .is_some()
            })
            .collect::<Vec<_>>()
    })
}

fn named(a: &EditorApp) -> bool {
    set_boxes(a).next().is_some()
}

fn linked(a: &EditorApp) -> bool {
    set_boxes(a).any(|l| l)
}

fn back_and_clear(a: &EditorApp) -> bool {
    a.mode == Mode::GameUi && !a.fix_still_needed()
}

pub const VARIABLE: GuideDef = GuideDef {
    id: "fix_variable",
    title: "Give {name} a value",
    result: "A {box} box in your rules, so {element} shows a real number while playing.",
    group: Group::Game,
    practice: None,
    steps: &[
        Step {
            name: "Open Logic",
            how: "Press Logic in the row of modes. Game rules, and the variables they keep, are made there.",
            sign: Sign::Mode(Mode::Logic),
            place: None,
        },
        Step {
            name: "Add a behaviour",
            how: "In Logic list on the left, pick The whole scene under Game rules on, then press Add a behaviour. If rules are already open, this ticks by itself.",
            sign: Sign::When("a set of rules is open", in_logic_with_rules),
            place: pointing(
                Mode::Logic,
                Spot::Named("logic.add_behaviour"),
                "Next: press this",
            ),
        },
        Step {
            name: "Add a {box} box",
            how: "Press Boxes on the left, open {group} and press {box}. The new box lands in the middle.",
            sign: Sign::When("the open rules have a {box} box", has_set_box),
            place: pointing(Mode::Logic, Spot::Named("logic.add.set_variable"), "Next"),
        },
        Step {
            name: "Name it {name}",
            how: "With the new box picked, open the {field} list in the Inspector and pick {name}. If it isn't there, pick New variable..., type {name} and press Enter. The spelling must match the HUD.{extra}",
            sign: Sign::When("a {box} box is named {name}", named),
            place: pointing(Mode::Logic, Spot::Named("logic.box_name"), "Pick {name}"),
        },
        Step {
            name: "Link it to {start}",
            how: "Drag from Then on {start} to Go on the {box} box. Without a link, nothing runs it.",
            sign: Sign::When("the {box} box is linked", linked),
            place: pointing(
                Mode::Logic,
                Spot::Named("logic.link"),
                "Drag from Then to Go",
            ),
        },
        Step {
            name: "Back to {screen}",
            how: "Press Take me back in this panel. Menus and HUD opens on {screen} with {element} picked.",
            sign: Sign::When(
                "Menus and HUD is open and the check is gone",
                back_and_clear,
            ),
            place: pointing(Mode::Logic, Spot::Named(TAKE_ME_BACK), "Next: Take me back"),
        },
    ],
};

/// The Take me back button in the Guide panel. Its outline shows in any mode.
pub const TAKE_ME_BACK: &str = "guide.take_me_back";

// ---- Walks for a setting of the element ------------------------------------

fn picked(a: &EditorApp) -> bool {
    let Some(f) = a.guide.as_ref().and_then(|g| g.fix.as_ref()) else {
        return false;
    };
    a.mode == Mode::GameUi && a.game_ui.screen == f.screen && a.game_ui.picked == f.element
}

fn gone(a: &EditorApp) -> bool {
    !a.fix_still_needed()
}

const PICK: Step = Step {
    name: "Pick {element}",
    how: "Click {element} under On this screen, on the left. Show me how picked it for you, so this is usually done already.",
    sign: Sign::When("{element} is picked", picked),
    place: pointing(
        Mode::GameUi,
        Spot::Named("game_ui.target_row"),
        "Next: press this",
    ),
};

macro_rules! here {
    ($konst:ident, $id:literal, $title:literal, $step:literal, $how:literal, $spot:literal, $tag:literal) => {
        pub const $konst: GuideDef = GuideDef {
            id: $id,
            title: $title,
            result: "{element} passes the check, on every preview screen.",
            group: Group::Game,
            practice: None,
            steps: &[
                PICK,
                Step {
                    name: $step,
                    how: $how,
                    sign: Sign::When("the check is gone", gone),
                    place: pointing(Mode::GameUi, Spot::Named($spot), $tag),
                },
            ],
        };
    };
}

here!(
    BACKING,
    "fix_backing",
    "Make {element} readable over the game",
    "Turn on Outline",
    "Under What it says, tick Outline (or Shadow). The game's colours change behind it, and an outline keeps it readable on all of them.",
    "game_ui.outline",
    "Next: tick this"
);
here!(
    CONTRAST,
    "fix_contrast",
    "Make {element} stand out",
    "Change its colour",
    "Under What it says, pick a lighter text colour, or make the panel behind it darker, until this check goes.",
    "game_ui.text_colour",
    "Next: change this"
);
here!(
    SMALL_TEXT,
    "fix_small_text",
    "Make {element} big enough to read",
    "Make the text bigger",
    "Look at it on is set to {preview}, where it's too small. Under What it says, raise Size, or raise Smallest under When text is too long.",
    "game_ui.text_size",
    "Next: make this bigger"
);
here!(
    SMALL_BUTTON,
    "fix_small_button",
    "Make {element} easy to hit",
    "Make it bigger",
    "Look at it on is set to {preview}. Under Where it sits, make Width and Height at least 44 px there.",
    "game_ui.size",
    "Next: make this bigger"
);
here!(
    OFF_EDGE,
    "fix_off_edge",
    "Keep {element} on the screen",
    "Bring it inside the screen",
    "Look at it on is set to {preview}, where it goes off the edge. Under Where it sits, click a square nearer to where it is, or make it smaller.",
    "game_ui.where_picture",
    "Next: pick a square"
);
here!(
    VALUE,
    "fix_value",
    "Say what {element} shows",
    "Name the value",
    "Type the name of the variable it shows or sets, such as Health. A Set variable box with the same name gives it its number.",
    "game_ui.value_name",
    "Next: type a name"
);
here!(
    DOES_NOTHING,
    "fix_does_nothing",
    "Give {element} something to do",
    "Add an action",
    "Under When pressed, press Add an action and pick what it does. Or, in Logic, add a When a button is pressed box named {element}.",
    "game_ui.add_action",
    "Next: press this"
);
here!(
    SCREEN,
    "fix_screen",
    "Make {element} open a screen",
    "Pick a screen that exists",
    "Under When pressed, pick one of your screens in the screen box of the Show screen or Hide screen action.",
    "game_ui.action_screen",
    "Next: pick a screen"
);
here!(
    SAME_NAME,
    "fix_same_name",
    "Give {element} its own name",
    "Rename it",
    "Type a new name in the box at the top of the Inspector. Rules tell buttons apart by name.",
    "game_ui.element_name",
    "Next: type a new name"
);

fn screen_open(a: &EditorApp) -> bool {
    a.mode == Mode::GameUi && a.game_ui.current().is_some() && a.game_ui.picked.is_none()
}

pub const START: GuideDef = GuideDef {
    id: "fix_start",
    title: "Show a screen when play starts",
    result: "Your HUD or main menu shows as soon as play starts.",
    group: Group::Game,
    practice: None,
    steps: &[
        Step {
            name: "Open your HUD or main menu",
            how: "Click it under Screens, on the left, and click empty space on the canvas so nothing on it is picked.",
            sign: Sign::When("a screen is open with nothing on it picked", screen_open),
            place: pointing(
                Mode::GameUi,
                Spot::Named("game_ui.screen_row"),
                "Next: press this",
            ),
        },
        Step {
            name: "Tick Shown at start",
            how: "Tick Shown at start in the Inspector.",
            sign: Sign::When("the check is gone", gone),
            place: pointing(
                Mode::GameUi,
                Spot::Named("game_ui.shown_at_start"),
                "Next: tick this",
            ),
        },
    ],
};

/// Every walk.
pub const FIXES: [&GuideDef; 11] = [
    &VARIABLE,
    &BACKING,
    &CONTRAST,
    &SMALL_TEXT,
    &SMALL_BUTTON,
    &OFF_EDGE,
    &VALUE,
    &DOES_NOTHING,
    &SCREEN,
    &SAME_NAME,
    &START,
];

/// The walk for a kind of check.
pub fn for_kind(kind: &IssueKind) -> &'static GuideDef {
    match kind {
        IssueKind::NoVariable { .. } => &VARIABLE,
        IssueKind::NoBacking => &BACKING,
        IssueKind::LowContrast => &CONTRAST,
        IssueKind::SmallText { .. } => &SMALL_TEXT,
        IssueKind::SmallButton { .. } => &SMALL_BUTTON,
        IssueKind::OffEdge { .. } => &OFF_EDGE,
        IssueKind::NoValue => &VALUE,
        IssueKind::DoesNothing => &DOES_NOTHING,
        IssueKind::NoScreenNamed | IssueKind::MissingScreen { .. } => &SCREEN,
        IssueKind::SameName => &SAME_NAME,
        IssueKind::NothingAtStart => &START,
    }
}

/// The Inspector section a walk's setting is in, to open it on the way.
pub fn section(kind: &IssueKind) -> Option<&'static str> {
    match kind {
        IssueKind::NoBacking | IssueKind::LowContrast | IssueKind::SmallText { .. } => {
            Some("words")
        }
        IssueKind::SmallButton { .. } | IssueKind::OffEdge { .. } => Some("where"),
        IssueKind::DoesNothing | IssueKind::NoScreenNamed | IssueKind::MissingScreen { .. } => {
            Some("pressed")
        }
        IssueKind::NoValue => Some("value"),
        _ => None,
    }
}

impl EditorApp {
    /// One of this walk's names, or "" outside a walk.
    pub fn guide_word(&self, key: &str) -> String {
        self.guide
            .as_ref()
            .and_then(|g| g.words.iter().find(|(k, _)| k == key))
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }

    /// The Things to check in Menus and HUD, for every screen.
    pub fn game_ui_issues(&self) -> Vec<Issue> {
        let names = crate::game_ui::RuleNames::of(&self.logic.behaviours);
        tf_ui::check(
            &self.game_ui.doc,
            &|n| names.has_variable(n),
            &|b| names.listens(b),
            &tf_ui::Estimate,
        )
    }

    /// Whether the check the running walk fixes is still there.
    pub fn fix_still_needed(&self) -> bool {
        let Some(f) = self.guide.as_ref().and_then(|g| g.fix.as_ref()) else {
            return false;
        };
        self.game_ui_issues().iter().any(|i| {
            i.kind == f.kind
                && (i.element == f.element || matches!(f.kind, IssueKind::NoVariable { .. }))
        })
    }

    /// Show me how: start the walk for a check and go to where it begins.
    pub fn show_me_how(&mut self, ctx: &eframe::egui::Context, issue: &Issue) {
        let def = for_kind(&issue.kind);
        let g = &self.game_ui;
        let element = issue
            .element
            .and_then(|id| g.doc.screens.get(issue.screen).and_then(|s| s.find(id)))
            .map(|e| e.name.trim().to_owned())
            .unwrap_or_default();
        let screen = g
            .doc
            .screens
            .get(issue.screen)
            .map(|s| s.name.clone())
            .unwrap_or_default();
        let set = Op::SetVariable.word();
        let mut words = vec![
            ("element".to_owned(), element.clone()),
            ("screen".to_owned(), screen),
            ("box".to_owned(), set.title.to_owned()),
            (
                "field".to_owned(),
                set.named.unwrap_or("Variable").to_owned(),
            ),
            ("group".to_owned(), set.group.word().to_owned()),
            ("start".to_owned(), Op::PlayStarts.word().title.to_owned()),
        ];
        let (name, extra) = match &issue.kind {
            IssueKind::NoVariable { name, bar } => (
                name.clone(),
                if *bar {
                    " For a bar, set To to the bar's top number so it starts full."
                } else {
                    ""
                },
            ),
            _ => (element, ""),
        };
        words.push(("name".to_owned(), name));
        words.push(("extra".to_owned(), extra.to_owned()));
        if let Some(p) = issue.kind.preview() {
            words.push(("preview".to_owned(), tf_ui::PREVIEWS[p].name.to_owned()));
            self.game_ui.preview = p;
        }
        // Go there: the screen and the element, and the section its setting is in.
        self.game_ui.screen = issue.screen;
        self.game_ui.picked = match issue.kind {
            IssueKind::NothingAtStart => None,
            _ => issue.element,
        };
        if let Some(key) = section(&issue.kind) {
            crate::ui_kit::Sections::new("game_ui_element").open_now(ctx, key);
        }
        if matches!(issue.kind, IssueKind::NoVariable { .. }) && self.logic.owner.is_none() {
            self.logic.owner = Some(SCENE.into());
        }
        self.start_guide(def);
        if let Some(g) = &mut self.guide {
            g.words = words;
            g.fix = Some(FixTarget {
                screen: issue.screen,
                element: issue.element,
                kind: issue.kind.clone(),
            });
        }
        let title = self
            .guide
            .as_ref()
            .map(|g| g.fill(def.title))
            .unwrap_or_default();
        self.message = format!("Show me how: {title}. The steps are in the Guide panel.");
    }

    /// Take me back: Menus and HUD on the walk's screen, with its element picked.
    pub fn take_me_back(&mut self) {
        let Some(f) = self.guide.as_ref().and_then(|g| g.fix.clone()) else {
            return;
        };
        if self.playing() {
            return;
        }
        self.set_mode(Mode::GameUi);
        if f.screen < self.game_ui.doc.screens.len() {
            self.game_ui.screen = f.screen;
            self.game_ui.picked = f.element;
            // An undo during the walk can take the element away again.
            if self.game_ui.picked_element().is_none() {
                self.game_ui.picked = None;
            }
        }
    }
}
