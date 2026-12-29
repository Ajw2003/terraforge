//! What a model has outside [`tf_model::Model`].
//!
//! A `Model` holds its shape (with materials and shading), modifiers,
//! place, turn and size. Other parts of the scene keep more for it, by the
//! model's id: its Physics settings, its game rules and its texture
//! painting. A pasted or duplicated model gets a new id, so Copy takes
//! these too and Paste and Duplicate put them on the new model. Otherwise a
//! ball set to Pushed by physics pastes as a ball that stays still.
//!
//! The test `every_part_of_a_scene_is_sorted_for_copied_models` doesn't
//! build when a part is added to the scene until it says whether that part
//! keeps anything per model.

use crate::app::EditorApp;
use crate::history::Snapshot;
use crate::physics_ui::model_key;
use tf_paint::PaintUndo;

/// Everything kept for one model outside the model itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelExtras {
    /// The Physics section (Solid, Trigger zone, Shape, Moves, Weight...).
    /// None: never changed, so the model uses the default.
    pub physics: Option<tf_physics::Settings>,
    /// Game rules made for this model in Logic mode.
    pub logic: Option<Vec<tf_logic::Behaviour>>,
    /// Its texture painting (layers share their pictures, so this is cheap).
    pub painting: Option<tf_paint::Project>,
}

impl ModelExtras {
    fn has_physics(&self) -> bool {
        self.physics.is_some()
    }
    fn has_logic(&self) -> bool {
        self.logic.is_some()
    }
    fn has_painting(&self) -> bool {
        self.painting.is_some()
    }
}

impl EditorApp {
    /// What the scene keeps for model `id` outside the model.
    pub fn model_extras(&self, id: u64) -> ModelExtras {
        let key = model_key(id);
        ModelExtras {
            physics: self.physics.by_key.get(&key).copied(),
            logic: self
                .logic
                .behaviours
                .get(&key)
                .filter(|rules| !rules.is_empty())
                .cloned(),
            painting: self.texpaint.doc.projects.get(&id).cloned(),
        }
    }

    /// Add to `before` the parts of the scene that putting `extras` on
    /// models will change, so one undo step takes them all back.
    pub(crate) fn snapshot_for_extras(&self, extras: &[ModelExtras], before: &mut Snapshot) {
        if extras.iter().any(ModelExtras::has_physics) {
            before.physics = Some(self.physics.by_key.clone());
        }
        if extras.iter().any(ModelExtras::has_logic) {
            before.logic = Some((
                self.logic.behaviours.clone(),
                self.logic.controls.clone(),
                self.logic.layers.clone(),
            ));
        }
        if extras.iter().any(ModelExtras::has_painting) {
            before.painting = Some(PaintUndo::Whole(Box::new(self.texpaint.doc.clone())));
        }
    }

    /// Put `extras` on model `id`. The caller records the undo step (see
    /// [`EditorApp::snapshot_for_extras`]).
    pub(crate) fn put_model_extras(&mut self, id: u64, extras: ModelExtras) {
        let ModelExtras {
            physics,
            logic,
            painting,
        } = extras;
        let key = model_key(id);
        if let Some(p) = physics {
            self.physics.by_key.insert(key.clone(), p);
        }
        if let Some(rules) = logic {
            self.logic.behaviours.insert(key, rules);
            // Recorded by the caller, so Logic mode has nothing new to record.
            self.logic.committed = self.logic.behaviours.clone();
        }
        if let Some(project) = painting {
            self.texpaint.doc.projects.insert(id, project);
            self.texpaint.after_history();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{LayoutState, Mode};
    use crate::left_off::LeftOff;
    use crate::settings::Settings;
    use eframe::egui;
    use std::sync::atomic::{AtomicU32, Ordering};
    use tf_core::glam::{Quat, Vec3};
    use tf_model::Primitive;
    use tf_model::modifiers::{Modifier, ModifierSlot};
    use tf_physics::{Moves, Shape};

    fn editor(name: &str) -> (EditorApp, std::path::PathBuf) {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tf_model_extras_{}_{}_{}",
            name,
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = EditorApp::start(
            dir.clone(),
            Settings::default(),
            LeftOff::default(),
            LayoutState::default(),
            None,
        );
        a.set_mode(Mode::Model);
        (a, dir)
    }

    /// A ball with something set in every part a model has: its own
    /// settings (modifier, material, shading, place, turn, size) and every
    /// part of [`ModelExtras`]. Returns its id.
    fn ball_with_everything(a: &mut EditorApp) -> u64 {
        a.add_shape(
            "Ball",
            Primitive::IcoSphere {
                radius: 0.5,
                subdivisions: 2,
            },
        );
        let id = a.models.doc.active.unwrap();
        a.start_painting(id);
        // Listed field by field, so a new part of ModelExtras doesn't build
        // here until this test sets it too.
        let extras = ModelExtras {
            physics: Some(tf_physics::Settings {
                solid: true,
                trigger_zone: false,
                shape: Shape::Ball,
                moves: Moves::PushedByPhysics,
                weight_kg: 12.0,
                bounce: 0.4,
                grip: 0.2,
                can_skip_on_water: true,
                layer: 9,
            }),
            logic: Some(vec![tf_logic::Behaviour::new("Roll when pushed")]),
            painting: a.texpaint.doc.projects.get(&id).cloned(),
        };
        assert!(extras.painting.is_some(), "the ball is painted");
        a.put_model_extras(id, extras);
        let m = a.models.doc.list.get_mut(id).unwrap();
        m.modifiers
            .push(ModifierSlot::new(Modifier::default_subdivision()));
        m.mesh.materials[0].name = "Rubber".into();
        for f in &mut m.mesh.faces {
            f.smooth = true;
        }
        m.transform.translation = Vec3::new(3.0, 2.0, -4.0);
        m.transform.rotation = Quat::from_rotation_y(0.7);
        m.transform.scale = Vec3::splat(1.5);
        a.flush_model_edits();
        let e = a.model_extras(id);
        assert!(e.physics.is_some() && e.logic.is_some() && e.painting.is_some());
        id
    }

    /// `copy` is the same model as `original`, apart from its id and name.
    fn same_model(a: &EditorApp, original: u64, copy: u64) {
        assert_ne!(original, copy, "a new model");
        let mut c = a.models.doc.list.get(copy).unwrap().clone();
        let o = a.models.doc.list.get(original).unwrap();
        assert_ne!(c.name, o.name, "the copy gets a name of its own");
        c.id = o.id;
        c.name = o.name.clone();
        assert_eq!(&c, o, "shape, materials, shading, modifiers and place");
        assert_eq!(
            a.model_extras(copy),
            a.model_extras(original),
            "physics, game rules and painting"
        );
    }

    #[test]
    fn a_pasted_ball_keeps_every_setting_and_one_undo_takes_it_out() {
        let ctx = egui::Context::default();
        let (mut a, dir) = editor("paste");
        let ball = ball_with_everything(&mut a);
        a.model_copy(&ctx);
        let before = a.models.doc.list.models.len();
        a.model_paste();
        let pasted = a.models.doc.active.unwrap();
        assert_eq!(a.models.doc.list.models.len(), before + 1, "{}", a.message);
        same_model(&a, ball, pasted);
        assert_eq!(
            a.physics.get(&model_key(pasted), None).moves,
            Moves::PushedByPhysics,
            "Play reads the pasted ball's physics by its id"
        );

        a.undo();
        assert!(a.models.doc.list.get(pasted).is_none());
        assert_eq!(
            a.model_extras(pasted),
            ModelExtras::default(),
            "one Ctrl+Z takes out the paste and everything that came with it"
        );
        a.redo();
        same_model(&a, ball, pasted);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn duplicate_keeps_every_setting() {
        let (mut a, dir) = editor("duplicate");
        let ball = ball_with_everything(&mut a);
        a.duplicate_models();
        let copy = a.models.doc.active.unwrap();
        same_model(&a, ball, copy);
        a.undo();
        assert_eq!(a.model_extras(copy), ModelExtras::default());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn paste_gives_the_settings_from_when_it_was_copied() {
        let ctx = egui::Context::default();
        let (mut a, dir) = editor("copied_when");
        let ball = ball_with_everything(&mut a);
        a.model_copy(&ctx);
        let copied = a.model_extras(ball);
        a.physics.by_key.remove(&model_key(ball));
        a.models.doc.list.remove(ball);
        a.flush_model_edits();
        a.model_paste();
        let pasted = a.models.doc.active.unwrap();
        assert_eq!(a.model_extras(pasted), copied);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_model_with_nothing_extra_pastes_without_touching_the_rest() {
        let ctx = egui::Context::default();
        let (mut a, dir) = editor("plain");
        a.add_shape("Cube", Primitive::Cube { size: 1.0 });
        a.model_copy(&ctx);
        let (physics, logic) = (a.physics.by_key.clone(), a.logic.behaviours.clone());
        a.model_paste();
        let pasted = a.models.doc.active.unwrap();
        assert_eq!(a.model_extras(pasted), ModelExtras::default());
        assert_eq!(a.physics.by_key, physics);
        assert_eq!(a.logic.behaviours, logic);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Every part of a scene, sorted by whether it keeps anything for a
    /// model by the model's id. A part added to the scene (and so to undo)
    /// stops this building until it is sorted here. If it keeps something
    /// per model, add it to [`ModelExtras`] too, so Copy, Paste and
    /// Duplicate carry it.
    #[test]
    fn every_part_of_a_scene_is_sorted_for_copied_models() {
        let Snapshot {
            // The model itself: tf_model::Model, copied whole.
            models: _,
            // Kept per model by its id: in ModelExtras.
            physics: _,
            logic: _,
            painting: _,
            // Not kept per model.
            heights: _,
            paint: _,
            terrain: _,
            objects: _,
            pools: _,
            characters: _,
            character_view: _,
            weather: _,
            look: _,
            plants: _,
            materials: _,
            library: _,
            textures: _,
            material_uses: _,
            selection: _,
            clipboard: _,
            effect: _,
            timeline: _,
            water: _,
            ui: _,
            biomes: _,
            sound: _,
            terrain_graph: _,
            budgets: _,
            build: _,
            player: _,
        } = Snapshot::default();
    }
}
