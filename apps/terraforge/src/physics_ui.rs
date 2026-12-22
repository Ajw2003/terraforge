//! Physics settings in the Inspector: is a thing solid, what shape stands
//! in for it, how it moves, and how heavy, bouncy and grippy it is.
//!
//! Settings are kept per Library object (every placed copy of a rock shares
//! them) under the object's key, like `builtin:boulder`, and per Model-mode
//! model under `model:<id>`. They go into the one undo list, are saved in
//! the scene file's `physics` section and are written into the exports.
//! What physics does with them is in `tf_physics`; see docs/PHYSICS.md.

use std::collections::BTreeMap;

use eframe::egui::{self, Color32, Rect, Stroke};
use tf_assets::Category;
use tf_core::glam::Vec3;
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
    /// Outlines worked out per Library object, with the settings and mesh
    /// revision they were made from.
    outlines: std::collections::HashMap<String, (Settings, u32, Outline)>,
}

type Outline = std::sync::Arc<Vec<(Vec3, Vec3)>>;

/// Show shapes draws objects only this close to the camera, in metres.
const OUTLINE_DISTANCE: f32 = 150.0;
/// And at most this many objects, nearest first.
const OUTLINE_OBJECTS: usize = 400;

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
fn rows(
    ui: &mut egui::Ui,
    now: &Settings,
    full: bool,
    layers: &tf_physics::Layers,
) -> Option<Settings> {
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
    layer_row(ui, &mut s.layer, layers);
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

/// Which layer it is on, picked from the layers that have names.
fn layer_row(ui: &mut egui::Ui, layer: &mut u8, layers: &tf_physics::Layers) {
    use crate::pick_list::{Choice, Picked, Picker};
    let named: Vec<u8> = (0..tf_physics::LAYERS)
        .filter(|&l| !layers.name(l).is_empty() || l == *layer)
        .collect();
    let choices: Vec<Choice> = named
        .iter()
        .map(|&l| {
            let name = layers.name(l);
            let label = if name.is_empty() {
                format!("{l}: (no name)")
            } else {
                format!("{l}: {name}")
            };
            Choice::labelled(l.to_string(), label)
        })
        .collect();
    let at = named.iter().position(|&l| l == *layer);
    let picker = Picker {
        what: "layer",
        note: "Layer\nWhich layer it is on, as Unity's gameObject.layer. Name layers and choose which pass through each other under Layers in the Logic list.",
        new: None,
        must_exist: true,
        empty: "",
        spot: None,
    };
    ui.horizontal(|ui| {
        ui.label("Layer");
        let current = layers.name(*layer).to_owned();
        if let Some(Picked::At(i)) = picker.show(ui, "physics_layer", &current, at, &choices) {
            *layer = named[i];
        }
    });
}

/// Calm blue for solid shapes; trigger zones are drawn dashed.
const OUTLINE: Color32 = Color32::from_rgb(90, 200, 230);

fn outline_of(settings: &Settings, points: &[Vec3], indices: &[u32]) -> Option<Outline> {
    let shape = tf_physics::resolve(settings, points, indices).ok()?;
    Some(std::sync::Arc::new(tf_physics::outline(&shape)))
}

impl EditorApp {
    /// Show shapes: each solid thing's physics shape as a thin outline.
    pub fn draw_physics_overlay(&mut self, ui: &egui::Ui, rect: Rect, aspect: f32) {
        use crate::layout::Mode;
        if !self.physics.show_shapes
            || matches!(
                self.mode,
                Mode::Materials | Mode::Effects | Mode::Characters
            )
        {
            return;
        }
        let screen = self.model_screen(rect, aspect);
        let painter = ui.painter_at(rect);
        let camera = self.camera.position;
        let mut near: Vec<(f32, tf_scatter::Instance)> = self
            .scatter
            .placements
            .iter()
            .map(|i| {
                let d = tf_core::glam::Vec2::new(i.x - camera.x, i.z - camera.z).length();
                (d, *i)
            })
            .filter(|(d, _)| *d < OUTLINE_DISTANCE)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(OUTLINE_OBJECTS);
        let mut lines: Vec<(Vec3, Vec3, bool)> = Vec::new();
        for (_, inst) in near {
            let Some(asset) = self.scatter.library.get(tf_assets::AssetId(inst.object)) else {
                continue;
            };
            let settings = self.physics.get(&asset.key, Some(asset.category));
            if !settings.is_active() {
                continue;
            }
            let cached = self
                .physics
                .outlines
                .get(&asset.key)
                .filter(|(s, rev, _)| *s == settings && *rev == asset.revision)
                .map(|(_, _, o)| o.clone());
            let outline = match cached {
                Some(o) => o,
                None => {
                    let points: Vec<Vec3> = asset
                        .mesh
                        .vertices
                        .iter()
                        .map(|v| Vec3::from(v.position))
                        .collect();
                    let Some(o) = outline_of(&settings, &points, &asset.mesh.indices) else {
                        continue;
                    };
                    self.physics
                        .outlines
                        .insert(asset.key.clone(), (settings, asset.revision, o.clone()));
                    o
                }
            };
            // While playing, moving copies are drawn where play has them.
            let (pos, rot, scale) = match self
                .scatter
                .play_poses
                .as_ref()
                .and_then(|p| p.get(&inst.id))
            {
                Some((pose, scale)) => (pose.position, pose.rotation, *scale),
                None => inst.placement(&self.terrain),
            };
            for (a, b) in outline.iter() {
                lines.push((
                    pos + rot * (*a * scale),
                    pos + rot * (*b * scale),
                    settings.trigger_zone,
                ));
            }
        }
        let models: Vec<(u64, Vec<Vec3>, Vec<u32>)> = self
            .models
            .world_meshes()
            .iter()
            .map(|(id, m)| {
                let mut idx = Vec::new();
                for f in 0..m.faces.len() as u32 {
                    let verts = &m.faces[f as usize].verts;
                    for t in m.triangulate_face(f) {
                        idx.extend(t.iter().map(|&i| verts[i]));
                    }
                }
                (*id, m.positions.clone(), idx)
            })
            .collect();
        for (id, points, idx) in models {
            let settings = self.physics.get(&model_key(id), None);
            if !settings.is_active() {
                continue;
            }
            // While playing, a moving model's outline goes where play has it.
            let moved = self
                .models
                .play_poses
                .as_ref()
                .and_then(|p| p.get(&id))
                .copied()
                .unwrap_or(tf_core::glam::Mat4::IDENTITY);
            if let Some(o) = outline_of(&settings, &points, &idx) {
                lines.extend(o.iter().map(|(a, b)| {
                    (
                        moved.transform_point3(*a),
                        moved.transform_point3(*b),
                        settings.trigger_zone,
                    )
                }));
            }
        }
        let stroke = Stroke::new(1.0, OUTLINE);
        for (a, b, dashed) in lines {
            let (Some(p), Some(q)) = (screen.project(a), screen.project(b)) else {
                continue;
            };
            if dashed {
                painter.extend(egui::Shape::dashed_line(&[p, q], stroke, 6.0, 4.0));
            } else {
                painter.line_segment([p, q], stroke);
            }
        }
    }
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
                    let changed = rows(ui, &now, full, &self.logic.layers);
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
