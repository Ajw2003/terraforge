//! Ready-made screens to start from: a main menu, a pause menu, a settings
//! page and a HUD. Each one passes [`crate::check`] as it comes.

use crate::UI_SCALE;
use crate::model::{
    Action, Align, Axis, BarEl, ButtonEl, Element, GroupEl, Kind, Look, Overflow, Place, Screen,
    SliderEl, TextEl, TextStyle,
};

/// The ready-made screens by name, in the order the editor lists them.
pub const NAMES: [&str; 5] = ["Main menu", "Pause", "Settings", "HUD", "Message"];

/// A ready-made screen by its name in [`NAMES`].
pub fn by_name(name: &str) -> Option<Screen> {
    match name {
        "Main menu" => Some(main_menu()),
        "Pause" => Some(pause()),
        "Settings" => Some(settings()),
        "HUD" => Some(hud()),
        "Message" => Some(message("Message", "You win!")),
        _ => None,
    }
}

/// What each ready-made screen is for, in one line.
pub fn about(name: &str) -> &'static str {
    match name {
        "Main menu" => {
            "Title, Play, Settings and Quit. Shown at start; the game waits until Play is pressed."
        }
        "Pause" => {
            "Go on, Settings and Quit over the darkened game. Show it with a Show screen box."
        }
        "Settings" => "A Menu and text size slider for players, and Back.",
        "HUD" => "The score in the top left and a health bar in the top right, over the game.",
        "Message" => {
            "Big words in the middle and Quit, over the darkened, waiting game: for You win or Time's up. Show it with a Show screen box."
        }
        _ => "",
    }
}

fn title(text: &str, size: f32) -> Element {
    Element::new(
        "Title",
        Kind::Text(TextEl {
            text: text.into(),
            style: TextStyle {
                size,
                overflow: Overflow::Shrink { smallest: 32.0 },
                shadow: true,
                ..TextStyle::default()
            },
        }),
        Place::at([0.5, 0.0], [0.0, 0.0], [720.0, size * 1.6]),
    )
}

fn button(name: &str, actions: Vec<Action>) -> Element {
    Element::new(
        name,
        Kind::Button(ButtonEl {
            text: name.into(),
            actions,
            ..ButtonEl::default()
        }),
        Place::at([0.5, 0.0], [0.0, 0.0], [360.0, 72.0]),
    )
}

fn column(name: &str, kids: Vec<Element>) -> Element {
    Element::new(
        name,
        Kind::Group(GroupEl {
            gap: 20.0,
            padding: 40.0,
            fit_contents: true,
            look: Look {
                fill: [24, 28, 34, 235],
                corner: 20.0,
                ..Look::default()
            },
            ..GroupEl::default()
        }),
        Place::at([0.5, 0.5], [0.0, 0.0], [400.0, 400.0]),
    )
    .with(kids)
}

fn hide_this() -> Action {
    Action::HideScreen {
        screen: String::new(),
        screen_id: 0,
    }
}

fn show(screen: &str) -> Action {
    Action::ShowScreen {
        screen: screen.into(),
        screen_id: 0,
    }
}

pub fn main_menu() -> Screen {
    let backdrop = Element::new(
        "Backdrop",
        Kind::Panel(Look {
            fill: [16, 20, 26, 200],
            corner: 0.0,
            ..Look::default()
        }),
        Place::fill_parent(0.0),
    );
    Screen {
        id: 0,
        name: "Main menu".into(),
        shown_at_start: true,
        pauses_game: true,
        dim_behind: false,
        elements: vec![
            backdrop,
            column(
                "Menu",
                vec![
                    title("My game", 72.0),
                    button("Play", vec![hide_this()]),
                    button("Settings", vec![show("Settings")]),
                    button("Quit", vec![Action::StopPlay]),
                ],
            ),
        ],
    }
}

/// Big words in the middle of the screen, such as "You win!", and Quit,
/// over the waiting game. Named `name`.
pub fn message(name: &str, text: &str) -> Screen {
    Screen {
        id: 0,
        name: name.into(),
        shown_at_start: false,
        pauses_game: true,
        dim_behind: true,
        elements: vec![column(
            "Menu",
            vec![title(text, 88.0), button("Quit", vec![Action::StopPlay])],
        )],
    }
}

pub fn pause() -> Screen {
    Screen {
        id: 0,
        name: "Pause".into(),
        shown_at_start: false,
        pauses_game: true,
        dim_behind: true,
        elements: vec![column(
            "Menu",
            vec![
                title("Paused", 56.0),
                button("Go on", vec![hide_this()]),
                button("Settings", vec![show("Settings")]),
                button("Quit", vec![Action::StopPlay]),
            ],
        )],
    }
}

pub fn settings() -> Screen {
    let label = Element::new(
        "Size label",
        Kind::Text(TextEl {
            text: "Menu and text size".into(),
            style: TextStyle {
                align: [Align::Start, Align::Centre],
                ..TextStyle::default()
            },
        }),
        Place::at([0.0, 0.0], [0.0, 0.0], [320.0, 56.0]),
    );
    let slider = Element::new(
        "Menu and text size",
        Kind::Slider(SliderEl {
            value: UI_SCALE.into(),
            min: 0.75,
            max: 1.5,
            step: 0.05,
            start: 1.0,
            ..SliderEl::default()
        }),
        Place::at([0.0, 0.0], [0.0, 0.0], [320.0, 56.0]),
    );
    let row = Element::new(
        "Size row",
        Kind::Group(GroupEl {
            arrange: crate::Arrange::Row,
            gap: 24.0,
            fit_contents: true,
            ..GroupEl::default()
        }),
        Place::at([0.5, 0.0], [0.0, 0.0], [664.0, 56.0]),
    )
    .with(vec![label, slider]);
    Screen {
        id: 0,
        name: "Settings".into(),
        shown_at_start: false,
        pauses_game: true,
        dim_behind: true,
        elements: vec![column(
            "Menu",
            vec![
                title("Settings", 56.0),
                row,
                button("Back", vec![hide_this()]),
            ],
        )],
    }
}

pub fn hud() -> Screen {
    let score = Element::new(
        "Score",
        Kind::Text(TextEl {
            text: "Score: {Score}".into(),
            style: TextStyle {
                size: 36.0,
                align: [Align::Start, Align::Centre],
                outline: true,
                ..TextStyle::default()
            },
        }),
        Place::at([0.0, 0.0], [40.0, 32.0], [420.0, 60.0]),
    );
    let health_label = Element::new(
        "Health label",
        Kind::Text(TextEl {
            text: "Health".into(),
            style: TextStyle {
                size: 24.0,
                align: [Align::End, Align::Centre],
                outline: true,
                ..TextStyle::default()
            },
        }),
        Place::at([1.0, 0.0], [-40.0, 28.0], [360.0, 36.0]),
    );
    let health = Element::new(
        "Health bar",
        Kind::Bar(BarEl::default()),
        Place {
            x: Axis::stick(1.0, -40.0, 360.0),
            y: Axis::stick(0.0, 68.0, 28.0),
        },
    );
    Screen {
        id: 0,
        name: "HUD".into(),
        shown_at_start: true,
        pauses_game: false,
        dim_behind: false,
        elements: vec![score, health_label, health],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Estimate, UiDoc, check};

    #[test]
    fn every_ready_made_screen_passes_its_checks() {
        let mut doc = UiDoc::default();
        for n in NAMES {
            doc.add_screen(by_name(n).unwrap());
            assert!(!about(n).is_empty());
        }
        let issues = check(&doc, &|_| true, &|_| false, &Estimate);
        assert!(issues.is_empty(), "{issues:#?}");
        assert!(by_name("Shop").is_none());
    }

    #[test]
    fn hud_values_and_buttons() {
        let mut doc = UiDoc::default();
        doc.add_screen(hud());
        doc.add_screen(main_menu());
        let used = doc.values_used();
        assert!(used.contains("Score") && used.contains("Health"));
        let names = doc.button_names();
        assert!(names.contains("Play") && names.contains("Quit"));
    }
}
