//! Physics settings in the Inspector: is a thing solid, what shape stands
//! in for it, how it moves, and how heavy, bouncy and grippy it is.
//!
//! Settings are kept per Library object (every placed copy of a rock shares
//! them) under the object's key, like `builtin:boulder`, and per Model-mode
//! model under `model:<id>`. They go into the one undo list, are saved in
//! the scene file's `physics` section and are written into the exports.
//! What physics does with them is in `tf_physics`; see docs/PHYSICS.md.

use std::collections::BTreeMap;

use eframe::egui;
use tf_assets::Category;
use tf_physics::{Moves, Settings, Shape};

use crate::app::EditorApp;
use crate::help::Note;
use crate::history::Snapshot;
use crate::settings::Detail;
use crate::ui_kit::{Kind, Sections};

/// Library object key or `model:<id>` to its physics settings. Things not
/// listed use [`default_for`].
pub type PhysicsMap = BTreeMap<String, Settings>;

#[derive(Default)]
pub struct PhysicsState {
    pub by_key: PhysicsMap,
    /// Draw each solid thing's shape as an outline in the 3D view.
    pub show_shapes: bool,
}

/// The key for a Model-mode model.
pub fn model_key(id: u64) -> String {
    format!("model:{id}")
}

/// Good guesses, so most scenes need no setup: trees get a solid trunk,
/// small plants are walked through, everything else is solid and stays still.
pub fn default_for(category: Option<Category>) -> Settings {
    match category {
        Some(Category::Trees) => Settings::for_plant(true),
        Some(Category::Plants) => Settings::for_plant(false),
        _ => Settings::default(),
    }
}

impl PhysicsState {
    /// The settings for a key, or the good guess for its kind.
    pub fn get(&self, key: &str, category: Option<Category>) -> Settings {
        self.by_key
            .get(key)
            .copied()
            .unwrap_or_else(|| default_for(category))
    }
}

/// One line for the closed section's header.
pub fn summary(s: &Settings) -> String {
    if s.trigger_zone {
        "Trigger zone".into()
    } else if !s.solid {
        "Walked through".into()
    } else {
        format!("Solid, {}", s.moves.word().to_lowercase())
    }
}

/// The controls. Returns the new settings when something changed.
fn rows(ui: &mut egui::Ui, now: &Settings, full: bool) -> Option<Settings> {
    let mut s = *now;
    ui.checkbox(&mut s.solid, "Solid").note(
        "Things bump into it while playing. Turn this off for grass, flowers \
         and anything people should walk through.",
    );
    ui.checkbox(&mut s.trigger_zone, "Trigger zone").note(
        "An invisible area that notices when something goes in or out. Game \
         rules use it, for example to open a door. Nothing bumps into it.",
    );
    ui.label("Shape");
    ui.horizontal_wrapped(|ui| {
        for shape in Shape::ALL {
            let note = match shape {
                Shape::Automatic => {
                    "TerraForge picks a box, a capsule or a wrapped shape from the model."
                }
                Shape::Box => "A box around the model. Quick, and good for crates and buildings.",
                Shape::Ball => "A ball around the model. Rolls.",
                Shape::Capsule => "An upright pill shape. Good for posts, trunks and people.",
                Shape::Exact => "The model's own triangles. Only for things that stay still.",
            };
            ui.selectable_value(&mut s.shape, shape, shape.word())
                .note(note);
        }
    });
    if s.shape == Shape::Exact && s.moves != Moves::StaysStill {
        ui.label("Exact only works for things that stay still, so Automatic is used.");
    }
    ui.label("Moves");
    ui.horizontal_wrapped(|ui| {
        for moves in Moves::ALL {
            let note = match moves {
                Moves::StaysStill => "Never moves, like rocks, buildings and the ground.",
                Moves::PushedByPhysics => "Falls, rolls and gets pushed around.",
                Moves::MovedByLogic => "Moved by game rules, and pushes things out of its way.",
            };
            ui.selectable_value(&mut s.moves, moves, moves.word())
                .note(note);
        }
    });
    if full {
        if s.moves == Moves::PushedByPhysics {
            ui.add(
                egui::Slider::new(&mut s.weight_kg, 0.1..=2000.0)
                    .logarithmic(true)
                    .text("Weight (kg)"),
            )
            .note("How heavy it is. Heavy things are harder to push.");
        }
        ui.add(egui::Slider::new(&mut s.bounce, 0.0..=1.0).text("Bounce"))
            .note("0 lands without bouncing; 1 bounces back as high as it fell.");
        ui.add(egui::Slider::new(&mut s.grip, 0.0..=1.0).text("Grip"))
            .note("How much it grips what it touches: 0 slides like ice, 1 sticks.");
        ui.checkbox(&mut s.can_skip_on_water, "Can skip on water")
            .note("Skips across lakes and rivers when it hits them fast and flat.");
    }
    (s != *now).then_some(s)
}

impl EditorApp {
    /// The Physics section for one key. `what` names the thing for History.
    /// `sections` is the panel's group, so only one section is open at a time.
    pub fn physics_section(
        &mut self,
        ui: &mut egui::Ui,
        sections: &Sections,
        key: &str,
        category: Option<Category>,
        what: &str,
    ) {
        let now = self.physics.get(key, category);
        let full = self.settings.detail == Detail::Full;
        let changed = sections
            .show(
                ui,
                "physics",
                Kind::Motion,
                "Physics",
                summary(&now),
                |ui| {
                    let changed = rows(ui, &now, full);
                    ui.checkbox(&mut self.physics.show_shapes, "Show shapes")
                        .note("Draws the shape physics uses for each solid thing as an outline.");
                    changed
                },
            )
            .flatten();
        if let Some(new) = changed {
            let before = self.physics.by_key.clone();
            self.physics.by_key.insert(key.to_owned(), new);
            self.history.push(
                format!("Changed physics for {what}"),
                Snapshot::physics(before),
            );
            self.message = format!("Changed physics for {what}. Ctrl+Z undoes it.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trees_are_solid_and_small_plants_are_walked_through() {
        assert!(default_for(Some(Category::Trees)).solid);
        assert!(!default_for(Some(Category::Plants)).solid);
        assert!(default_for(Some(Category::Rocks)).solid);
        assert!(default_for(None).solid);
    }

    #[test]
    fn a_saved_setting_wins_over_the_guess() {
        let mut p = PhysicsState::default();
        let still = p.get("builtin:boulder", Some(Category::Rocks));
        assert_eq!(still.moves, Moves::StaysStill);
        p.by_key.insert(
            "builtin:boulder".into(),
            Settings {
                moves: Moves::PushedByPhysics,
                ..Settings::default()
            },
        );
        assert_eq!(
            p.get("builtin:boulder", Some(Category::Rocks)).moves,
            Moves::PushedByPhysics
        );
    }

    #[test]
    fn the_summary_says_what_it_does() {
        assert_eq!(summary(&Settings::default()), "Solid, stays still");
        assert_eq!(summary(&Settings::for_plant(false)), "Walked through");
        let zone = Settings {
            trigger_zone: true,
            ..Settings::default()
        };
        assert_eq!(summary(&zone), "Trigger zone");
    }
}
