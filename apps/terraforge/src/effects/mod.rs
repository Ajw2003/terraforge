//! Effects mode: particle effects such as sparks, splashes, spell trails and
//! portals, shown on a small stage of their own and sent to Unity.
//!
//! The effect itself, its simulation, presets, files and the Unity export
//! live in `tf_fx`, so they can be tested without a window. This module
//! holds the editor's side: what is open, the preview, undo and files.

mod panel;
mod view;
pub use view::Projector;

use crate::app::EditorApp;
use crate::history::Snapshot;
use eframe::egui;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tf_core::glam::Vec3;
use tf_fx::{Effect, Env, FxEvent, Motion, Preset, Sim};
use tf_weather::WeatherState;

/// Seconds a ripple ring stays on the preview water.
const RIPPLE_SHOWN: f32 = 1.2;

/// An effect shown before it replaces or joins the open one.
pub struct EffectPreview {
    pub effect: Effect,
    /// What would change, in plain words.
    pub summary: String,
    /// Can be added to the open effect as more emitters.
    pub can_add: bool,
}

/// The camera that turns around the effect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Orbit {
    /// Radians around the effect.
    pub yaw: f32,
    /// Radians above the ground, looking down.
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
}

impl Default for Orbit {
    fn default() -> Self {
        Self {
            yaw: 0.5,
            pitch: 0.42,
            distance: 11.0,
            target: Vec3::new(0.0, 0.8, 0.0),
        }
    }
}

impl Orbit {
    /// A camera at this orbit, for projecting points.
    pub fn camera(&self) -> tf_core::FlyCamera {
        let mut c = tf_core::FlyCamera {
            yaw: self.yaw,
            pitch: -self.pitch,
            near: 0.05,
            far: 500.0,
            ..Default::default()
        };
        c.position = self.target - c.forward() * self.distance;
        c
    }
}

pub struct EffectsState {
    /// The effect being made. Changes go into the one undo history.
    pub effect: Effect,
    /// The effect as last recorded in the history, to spot new changes.
    committed: Effect,
    pub preview: Option<EffectPreview>,
    /// Which emitter the Inspector shows.
    pub selected: usize,
    pub sim: Sim,
    /// Was the preview showing `preview` or `effect` last frame.
    sim_shows_preview: bool,
    /// While paused at the start, show a still moment where particles are out.
    still_pending: bool,
    /// Move the camera to fit the particles once they are out.
    pub frame_pending: bool,
    pub playing: bool,
    /// Push particles with the wind from Sky and Weather.
    pub weather_wind: bool,
    pub water: bool,
    pub orbit: Orbit,
    /// Ripples the effect asked for: where, how wide, and when.
    pub ripples: Vec<(Vec3, f32, f32)>,
    /// Pictures for sprites, by name or file path.
    pub textures: HashMap<String, egui::TextureHandle>,
    /// Picture files that could not be read, so each is reported once.
    pub missing_pictures: Vec<String>,
    /// Where the effect was last saved or opened.
    pub file: Option<PathBuf>,
}

impl Default for EffectsState {
    fn default() -> Self {
        let effect = Preset::Sparks.effect();
        let sim = Sim::new(&effect, &Env::calm());
        Self {
            committed: effect.clone(),
            effect,
            preview: None,
            selected: 0,
            sim,
            sim_shows_preview: false,
            still_pending: true,
            frame_pending: true,
            playing: false,
            weather_wind: false,
            water: true,
            orbit: Orbit::default(),
            ripples: Vec::new(),
            textures: HashMap::new(),
            missing_pictures: Vec::new(),
            file: None,
        }
    }
}

impl EffectsState {
    /// What the stage shows: the preview if there is one.
    pub fn shown(&self) -> &Effect {
        self.preview.as_ref().map_or(&self.effect, |p| &p.effect)
    }

    /// Start the preview from the beginning.
    pub fn restart(&mut self) {
        self.sim = Sim::new(self.shown(), &Env::calm());
        self.ripples.clear();
        self.still_pending = true;
    }

    /// Point the camera at the particles, close enough to see them well.
    pub fn frame_particles(&mut self) {
        let effect = self.shown();
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for p in &self.sim.particles {
            let at = self.sim.world_pos(effect, p);
            lo = lo.min(at);
            hi = hi.max(at);
        }
        let origin = self.sim.origin();
        lo = lo.min(origin.with_y(origin.y.max(0.0)));
        hi = hi.max(origin);
        if effect.preview.motion == Motion::Skip {
            lo = lo.min(Vec3::new(-6.0, 0.0, -1.0));
            hi = hi.max(Vec3::new(5.0, 1.0, 1.0));
        }
        let size = (hi - lo).max_element().max(0.6);
        self.orbit.target = (lo + hi) * 0.5;
        self.orbit.distance = (size * 1.6).clamp(1.5, 40.0);
    }

    /// A moment worth showing as a still picture: most particles are out.
    pub fn still_moment(&self) -> f32 {
        let e = self.shown();
        if e.preview.motion == Motion::Skip {
            return 1.2;
        }
        (e.duration * 0.5)
            .min(e.longest_life() * 0.4 + 0.05)
            .clamp(0.1, 2.0)
    }
}

/// Short words for what changed between two versions of an effect.
pub fn describe_change(before: &Effect, after: &Effect) -> String {
    if before.emitters.len() < after.emitters.len() {
        return "Added an emitter".into();
    }
    if before.emitters.len() > after.emitters.len() {
        return "Removed an emitter".into();
    }
    if before.name != after.name {
        return format!("Renamed the effect to {}", after.name);
    }
    for (b, a) in before.emitters.iter().zip(&after.emitters) {
        if b != a {
            if b.name != a.name {
                return format!("Renamed {} to {}", b.name, a.name);
            }
            return format!("Changed {}", a.name);
        }
    }
    if before.preview != after.preview {
        return "Changed how the preview moves".into();
    }
    "Changed the effect's timing".into()
}

impl EditorApp {
    /// Record an effect change in the history once the mouse is let go, so
    /// one slider drag is one undo step.
    pub fn commit_effect_change(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input() {
            return;
        }
        let fx = &mut self.fx;
        if fx.effect != fx.committed {
            let label = describe_change(&fx.committed, &fx.effect);
            let before = std::mem::replace(&mut fx.committed, fx.effect.clone());
            self.history.push(label.clone(), Snapshot::effect(before));
            self.message = format!("{label}. Ctrl+Z undoes it.");
        }
    }

    /// After undo or redo changed the effect.
    pub fn effect_restored(&mut self) {
        let fx = &mut self.fx;
        fx.committed = fx.effect.clone();
        fx.selected = fx.selected.min(fx.effect.emitters.len().saturating_sub(1));
        fx.restart();
        fx.frame_pending = true;
    }

    /// Show a preset on the stage before it is used.
    pub fn preview_preset(&mut self, preset: Preset) {
        self.fx.preview = Some(EffectPreview {
            effect: preset.effect(),
            summary: format!("{}.", preset.label()),
            can_add: true,
        });
        self.fx.frame_pending = true;
        self.message = format!(
            "Showing {}. Apply uses it, Add puts it beside your effect, Esc cancels.",
            preset.label()
        );
    }

    /// Use the previewed effect in place of the open one.
    pub fn apply_effect_preview(&mut self, add: bool) {
        let Some(p) = self.fx.preview.take() else {
            return;
        };
        let before = self.fx.effect.clone();
        let label = if add {
            let first = self.fx.effect.emitters.len();
            self.fx.effect.append(&p.effect);
            self.fx.selected = first;
            format!("Added {} to the effect", p.effect.name)
        } else {
            self.fx.effect = p.effect;
            self.fx.selected = 0;
            format!("Used {}", self.fx.effect.name)
        };
        self.fx.committed = self.fx.effect.clone();
        self.history.push(label.clone(), Snapshot::effect(before));
        self.fx.restart();
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    pub fn cancel_effect_preview(&mut self) {
        if self.fx.preview.take().is_some() {
            self.fx.restart();
            self.message = "Dropped the preview. Nothing changed.".into();
        }
    }

    /// Advance the stage's simulation by one frame.
    pub fn advance_effect(&mut self, ctx: &egui::Context, dt: f32) {
        let weather = WeatherState::compute(&self.weather, self.weather_clock);
        let fx = &mut self.fx;
        let showing_preview = fx.preview.is_some();
        if showing_preview != fx.sim_shows_preview {
            fx.sim_shows_preview = showing_preview;
            fx.restart();
        }
        if !fx.playing {
            if fx.still_pending {
                fx.still_pending = false;
                let t = fx.still_moment();
                self.show_effect_at(t);
                if self.fx.frame_pending {
                    self.fx.frame_pending = false;
                    self.fx.frame_particles();
                }
            }
            return;
        }
        fx.still_pending = false;
        let shown = fx.preview.as_ref().map_or(&fx.effect, |p| &p.effect);
        let calm = |_: Vec3| Vec3::ZERO;
        let blowing = |p: Vec3| weather.wind_at(p);
        let env = Env {
            motion: shown.preview.motion,
            height: shown.preview.height,
            water_level: fx.water.then_some(0.0),
            wind: if fx.weather_wind { &blowing } else { &calm },
        };
        fx.sim.advance(shown, &env, dt);
        let frame_now = fx.frame_pending && fx.sim.time >= fx.still_moment();
        let now = fx.sim.time;
        for ev in fx.sim.take_events() {
            if let FxEvent::Ripple { at, radius, .. } = ev {
                fx.ripples.push((at, radius, now));
            }
        }
        fx.ripples
            .retain(|r| now - r.2 < RIPPLE_SHOWN && now >= r.2);
        if fx.sim.finished(shown) && shown.preview.motion != Motion::Skip {
            if self.settings.reduce_motion {
                fx.playing = false;
            } else {
                fx.restart();
            }
        }
        if frame_now {
            fx.frame_pending = false;
            fx.frame_particles();
        }
        ctx.request_repaint();
    }

    /// Jump the stage to `time` seconds, as a still picture.
    pub fn show_effect_at(&mut self, time: f32) {
        let weather = WeatherState::compute(&self.weather, self.weather_clock);
        let fx = &mut self.fx;
        let shown = fx.preview.as_ref().map_or(&fx.effect, |p| &p.effect);
        let calm = |_: Vec3| Vec3::ZERO;
        let blowing = |p: Vec3| weather.wind_at(p);
        let env = Env {
            motion: shown.preview.motion,
            height: shown.preview.height,
            water_level: fx.water.then_some(0.0),
            wind: if fx.weather_wind { &blowing } else { &calm },
        };
        fx.sim.run_to(shown, &env, time);
        fx.sim.take_events();
        fx.ripples.clear();
    }

    pub fn toggle_effect_playing(&mut self) {
        self.fx.playing = !self.fx.playing;
        // Play after a play-once effect has ended starts it again.
        if self.fx.playing {
            let shown = self.fx.shown();
            if self.fx.sim.finished(shown) {
                self.fx.restart();
            }
        }
        self.message = if self.fx.playing {
            "Playing the effect. Space pauses it.".into()
        } else {
            "Paused the effect. Space plays it again.".into()
        };
    }

    pub fn frame_effect(&mut self) {
        self.fx.orbit = Orbit::default();
        self.fx.frame_particles();
        self.message = "Moved the camera back to the whole effect.".into();
    }

    /// File > Save effect.
    pub fn save_effect_dialog(&mut self) {
        let stem = tf_fx::file::file_stem(&self.fx.effect.name);
        let Some(path) = crate::file_dialog::FileDialog::new()
            .add_filter("TerraForge effect", &["json"])
            .set_file_name(format!("{stem}.{}", tf_fx::file::EXTENSION))
            .save_file()
        else {
            return;
        };
        self.save_effect(&path);
    }

    pub fn save_effect(&mut self, path: &Path) {
        let text = tf_fx::file::to_json(&self.fx.effect);
        self.message = match std::fs::write(path, text) {
            Ok(()) => {
                self.fx.file = Some(path.to_path_buf());
                format!("Saved the effect to {}.", path.display())
            }
            Err(e) => {
                let text = format!("Could not save {}: {e}", path.display());
                self.notices.push(text.clone());
                text
            }
        };
    }

    /// File > Open effect: shown as a preview first.
    pub fn open_effect_dialog(&mut self) {
        if let Some(path) = crate::file_dialog::FileDialog::new()
            .add_filter("TerraForge effect", &["json"])
            .pick_file()
        {
            self.open_effect(&path);
        }
    }

    pub fn open_effect(&mut self, path: &Path) {
        let read = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|t| tf_fx::file::from_json(&t));
        match read {
            Ok((effect, notes)) => {
                for n in &notes {
                    self.notices.push(format!("{}: {n}", path.display()));
                }
                let fixed = if notes.is_empty() {
                    String::new()
                } else {
                    format!(
                        " {} setting(s) were out of range and were fixed; see Notices.",
                        notes.len()
                    )
                };
                self.fx.preview = Some(EffectPreview {
                    summary: format!("{} from {}.{fixed}", effect.name, file_name(path)),
                    effect,
                    can_add: true,
                });
                self.fx.file = Some(path.to_path_buf());
                self.fx.frame_pending = true;
                if self.mode != crate::layout::Mode::Effects {
                    self.set_mode(crate::layout::Mode::Effects);
                }
                self.message = "Showing the effect file. Apply opens it, Esc cancels.".into();
            }
            Err(e) => {
                self.message = format!("Could not open {}: {e}", path.display());
                self.notices.push(self.message.clone());
            }
        }
    }

    /// File > Export effect for Unity.
    pub fn export_effect_for_unity(&mut self) {
        let stem = tf_fx::file::file_stem(&self.fx.effect.name);
        let dir = std::env::current_dir()
            .unwrap_or_default()
            .join("exports")
            .join("unity_effects")
            .join(&stem);
        self.message = match tf_fx::unity::write(&self.fx.effect, &dir) {
            Ok(files) => format!(
                "Saved {} files to {}. In Unity, select {stem}.effect.json and choose Assets > TerraForge > Build particle effect.",
                files.len(),
                dir.display()
            ),
            Err(e) => {
                let text = format!("Could not export the effect: {e}");
                self.notices.push(text.clone());
                text
            }
        };
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_named() {
        let a = Preset::Splash.effect();
        let mut b = a.clone();
        b.emitters[1].start.speed.max += 1.0;
        assert_eq!(
            describe_change(&a, &b),
            format!("Changed {}", a.emitters[1].name)
        );
        b.emitters.pop();
        assert_eq!(describe_change(&a, &b), "Removed an emitter");
        let mut c = a.clone();
        c.name = "Big splash".into();
        assert_eq!(describe_change(&a, &c), "Renamed the effect to Big splash");
    }

    #[test]
    fn orbit_looks_at_its_target() {
        let o = Orbit::default();
        let cam = o.camera();
        let to = (o.target - cam.position).normalize();
        assert!(to.dot(cam.forward()) > 0.999);
        assert!((cam.position.distance(o.target) - o.distance).abs() < 1e-3);
        assert!(cam.position.y > o.target.y);
    }
}
