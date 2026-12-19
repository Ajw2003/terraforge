//! Animate mode: the Timeline. The sequence lives in `tf_timeline`; this
//! module holds what the editor adds around it: the play head, what is
//! picked, one History line per change, the shot camera in the 3D view,
//! render out and the Unity export.

mod inspector;
mod overlay;
mod panel;
mod render;
mod sound;

use crate::app::EditorApp;
use crate::history::Snapshot;
use crate::layout::Mode;
use tf_core::FlyCamera;
use tf_scatter::Instance;
use tf_select::ItemKind;
use tf_timeline::{
    CameraPose, Channel, Ease, Place, Playback, Sample, Sequence, Setting, Settings, Target,
    TrackKind, nearest_angle,
};
use tf_weather::WeatherSettings;

pub use render::{RenderJob, RenderSettings, file_safe};

/// The one character in the scene, until scenes hold more than one.
pub const CHARACTER: Target = Target::Character(0);

/// One weather setting the Timeline keys: its name in files (the same as in
/// weather.json), where it goes round (0 = it does not), and how to read and
/// write it.
pub struct WeatherKey {
    pub name: &'static str,
    pub wrap: f32,
    pub get: fn(&WeatherSettings) -> f32,
    pub set: fn(&mut WeatherSettings, f32),
}

/// The weather settings a Weather track keys. The rest (sunrise, sun path,
/// ground wetness) stay as set in Sky and Weather mode.
pub const WEATHER_KEYS: [WeatherKey; 9] = [
    WeatherKey {
        name: "time_of_day",
        wrap: 24.0,
        get: |w| w.time_of_day,
        set: |w, v| w.time_of_day = v.rem_euclid(24.0),
    },
    WeatherKey {
        name: "clouds",
        wrap: 0.0,
        get: |w| w.clouds,
        set: |w, v| w.clouds = v.clamp(0.0, 1.0),
    },
    WeatherKey {
        name: "fog",
        wrap: 0.0,
        get: |w| w.fog,
        set: |w, v| w.fog = v.clamp(0.0, 1.0),
    },
    WeatherKey {
        name: "fog_height",
        wrap: 0.0,
        get: |w| w.fog_height,
        set: |w, v| w.fog_height = v.max(1.0),
    },
    WeatherKey {
        name: "rain",
        wrap: 0.0,
        get: |w| w.rain,
        set: |w, v| w.rain = v.clamp(0.0, 1.0),
    },
    WeatherKey {
        name: "snow",
        wrap: 0.0,
        get: |w| w.snow,
        set: |w, v| w.snow = v.clamp(0.0, 1.0),
    },
    WeatherKey {
        name: "wind_speed",
        wrap: 0.0,
        get: |w| w.wind_speed,
        set: |w, v| w.wind_speed = v.max(0.0),
    },
    WeatherKey {
        name: "wind_from",
        wrap: 360.0,
        get: |w| w.wind_from,
        set: |w, v| w.wind_from = v.rem_euclid(360.0),
    },
    WeatherKey {
        name: "gusts",
        wrap: 0.0,
        get: |w| w.gusts,
        set: |w, v| w.gusts = v.clamp(0.0, 1.0),
    },
];

/// What is picked on the Timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    Track(u32),
    /// A key (or a clip strip on a clips track), by index on the track.
    Item {
        track: u32,
        index: usize,
    },
    /// A camera cut, by index in `Sequence::cuts`.
    Cut(usize),
}

impl Picked {
    pub fn track(self) -> Option<u32> {
        match self {
            Self::Track(t) | Self::Item { track: t, .. } => Some(t),
            Self::Cut(_) => None,
        }
    }
}

/// Which camera the 3D view looks through in Animate mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LookThrough {
    /// The camera you fly with. Camera tracks show as markers.
    #[default]
    FreeView,
    /// The camera the camera cuts pick at the play head.
    ShotCamera,
}

/// A slider or key drag in progress: one History line when it ends.
pub struct EditDrag {
    pub before: Sequence,
    pub label: String,
    pub moved: bool,
}

pub struct TimelineState {
    pub seq: Sequence,
    pub play: Playback,
    pub picked: Option<Picked>,
    pub look: LookThrough,
    /// The free camera, kept while the view looks through the shot camera.
    pub free_camera: Option<FlyCamera>,
    /// The shot view the 3D view was last set to. When the camera no
    /// longer matches it, the user moved the view and it is not keyed.
    pub shot_shown: Option<CameraPose>,
    pub moved_not_keyed: bool,
    pub edit: Option<EditDrag>,
    pub render: RenderSettings,
    pub job: Option<RenderJob>,
}

impl Default for TimelineState {
    fn default() -> Self {
        Self {
            seq: Sequence::default(),
            play: Playback {
                looping: true,
                ..Default::default()
            },
            picked: None,
            look: LookThrough::default(),
            free_camera: None,
            shot_shown: None,
            moved_not_keyed: false,
            edit: None,
            render: RenderSettings::default(),
            job: None,
        }
    }
}

/// Timeline settings for this weather.
pub fn settings_from_weather(w: &WeatherSettings) -> Settings {
    Settings::new(
        WEATHER_KEYS
            .iter()
            .map(|k| Setting {
                name: k.name.into(),
                value: (k.get)(w),
                wrap: k.wrap,
            })
            .collect(),
    )
}

/// The weather that `settings` give, starting from `base` for anything they
/// leave out.
pub fn weather_from_settings(base: &WeatherSettings, s: &Settings) -> WeatherSettings {
    let mut w = *base;
    for k in &WEATHER_KEYS {
        if let Some(v) = s.get(k.name) {
            (k.set)(&mut w, v);
        }
    }
    w
}

/// The camera pose of a fly camera (angles in degrees, `turn` kept close
/// to `near` so keys never spin the long way round).
pub fn pose_from_camera(cam: &FlyCamera, near: Option<f32>) -> CameraPose {
    let turn = cam.yaw.to_degrees();
    CameraPose {
        position: cam.position,
        turn: near.map_or(turn, |n| nearest_angle(n, turn, 360.0)),
        tilt: cam.pitch.to_degrees(),
        fov: cam.fov_y.to_degrees(),
    }
}

/// A fly camera that sees what `pose` sees. Near, far and speed come from `like`.
pub fn camera_from_pose(pose: &CameraPose, like: &FlyCamera) -> FlyCamera {
    FlyCamera {
        position: pose.position,
        yaw: pose.turn.to_radians(),
        pitch: pose.tilt.to_radians().clamp(-1.55, 1.55),
        fov_y: pose.fov.clamp(5.0, 120.0).to_radians(),
        ..like.clone()
    }
}

fn same_view(a: &FlyCamera, b: &FlyCamera) -> bool {
    a.position.distance(b.position) < 1e-3
        && (a.yaw - b.yaw).abs() < 1e-4
        && (a.pitch - b.pitch).abs() < 1e-4
        && (a.fov_y - b.fov_y).abs() < 1e-4
}

/// "2.40 s".
pub fn secs(t: f32) -> String {
    format!("{t:.2} s")
}

impl EditorApp {
    /// Change the sequence as one History line.
    pub fn timeline_change(
        &mut self,
        label: impl Into<String>,
        change: impl FnOnce(&mut Sequence),
    ) {
        let label = label.into();
        let before = self.tl.seq.clone();
        change(&mut self.tl.seq);
        if before == self.tl.seq {
            return;
        }
        self.history.push(label.clone(), Snapshot::timeline(before));
        self.message = format!("{label}. Ctrl+Z undoes it.");
        self.timeline_restored();
    }

    /// Slider and key drags: one History line per drag, or straight away
    /// for a typed value. Call before making the change.
    pub fn timeline_drag(&mut self, r: &eframe::egui::Response, label: &str) {
        if r.drag_started() && self.tl.edit.is_none() {
            self.tl.edit = Some(EditDrag {
                before: self.tl.seq.clone(),
                label: label.to_string(),
                moved: false,
            });
        }
        if r.changed() {
            match &mut self.tl.edit {
                Some(d) => d.moved = true,
                None => {
                    self.history
                        .push(label, Snapshot::timeline(self.tl.seq.clone()));
                    self.message = format!("{label}. Ctrl+Z undoes it.");
                }
            }
        }
    }

    /// Ends a drag started with `timeline_drag` (call every frame).
    pub fn finish_timeline_drag(&mut self, still_dragging: bool) {
        if still_dragging {
            return;
        }
        if let Some(d) = self.tl.edit.take()
            && d.moved
            && d.before != self.tl.seq
        {
            self.history
                .push(d.label.clone(), Snapshot::timeline(d.before));
            self.message = format!("{}. Ctrl+Z undoes it.", d.label);
        }
    }

    /// After undo, redo or a change: keep the pick and play head valid.
    pub fn timeline_restored(&mut self) {
        let seq = &self.tl.seq;
        self.tl.play.time = self.tl.play.time.clamp(0.0, seq.length);
        self.tl.picked = match self.tl.picked {
            Some(Picked::Item { track, index }) => match seq.track(track) {
                Some(t) if index < t.key_count() => Some(Picked::Item { track, index }),
                Some(_) => Some(Picked::Track(track)),
                None => None,
            },
            Some(Picked::Track(t)) => seq.track(t).map(|_| Picked::Track(t)),
            Some(Picked::Cut(i)) => (i < seq.cuts.len()).then_some(Picked::Cut(i)),
            None => None,
        };
        self.tl.shot_shown = None;
        self.tl.moved_not_keyed = false;
    }

    /// What the Timeline says at `time`.
    pub fn timeline_sample(&self, time: f32) -> Sample {
        let ch = self.chars.doc.character.clone();
        self.tl
            .seq
            .sample(time, |target, name| match (target, &ch) {
                (Target::Character(0), Some(ch)) => tf_timeline::pose::clip_length(ch, name),
                _ => None,
            })
    }

    /// Show the character as the Timeline has it at `time`.
    pub fn show_timeline_at(&mut self, time: f32) {
        let sample = self.timeline_sample(time);
        let mut show = crate::characters::TimelineShow::default();
        if let Some(ch) = self.chars.doc.character.clone()
            && let Some(skel) = ch.skeleton.as_ref()
        {
            let edited = self
                .chars
                .doc
                .pose
                .clone()
                .filter(|p| p.local.len() == skel.len())
                .unwrap_or_else(|| tf_anim::Pose::rest(skel));
            let key = sample
                .poses
                .iter()
                .find(|(t, _)| *t == CHARACTER)
                .map(|(_, k)| k);
            let playing = sample
                .clips
                .iter()
                .find(|(t, _)| *t == CHARACTER)
                .map_or(&[][..], |(_, list)| list.as_slice());
            if key.is_some() || !playing.is_empty() {
                // A Pose key is the base; clips playing now still win
                // for the bones they move.
                let base = key.map_or(edited.clone(), |k| k.apply(skel, &edited).0);
                show.pose = tf_timeline::pose::character_pose(&ch, &base, playing);
            }
        }
        show.place = sample
            .places
            .iter()
            .find(|(t, _)| *t == CHARACTER)
            .map(|(_, p)| *p);
        self.chars.timeline = Some(show);
        self.show_objects(&sample.places);
    }

    /// The weather shown now: the Timeline's in Animate mode.
    pub fn shown_weather(&self) -> WeatherSettings {
        self.weather_at(self.tl.play.time)
    }

    /// The weather at `time` on the Timeline (outside Animate mode and
    /// render out: the weather as set in Sky and Weather mode).
    pub fn weather_at(&self, time: f32) -> WeatherSettings {
        if self.mode != Mode::Animate && self.tl.job.is_none() {
            return self.weather;
        }
        match self.timeline_sample(time).settings {
            Some(s) => weather_from_settings(&self.weather, &s),
            None => self.weather,
        }
    }

    /// The weather clock for the view. In Animate mode clouds and rain
    /// move with the play head, so the view shows what the movie will.
    pub fn shown_clock(&self) -> f32 {
        if self.mode == Mode::Animate {
            self.tl.play.time
        } else {
            self.weather_clock
        }
    }

    /// Where the character stands when no place track says otherwise.
    pub fn default_place(&self) -> Place {
        self.character_home()
    }

    /// Where `target` stands when no key says otherwise: the character's
    /// home, or the placed object as it is in the scene.
    pub fn home_place(&self, target: &Target) -> Option<Place> {
        match target {
            Target::Character(_) => Some(self.default_place()),
            Target::Object(id) => self.scatter.placements.get(*id).map(|i| Place {
                position: i.position(&self.terrain),
                turn: i.yaw.to_degrees(),
                size: i.scale,
            }),
        }
    }

    /// A plain name for what a track moves.
    pub fn target_name(&self, target: &Target) -> String {
        match target {
            Target::Character(_) => self.character_name(),
            Target::Object(id) => match self.scatter.placements.get(*id) {
                Some(i) => self
                    .scatter
                    .library
                    .get(tf_assets::AssetId(i.object))
                    .map(|a| format!("{} {id}", a.name))
                    .unwrap_or_else(|| format!("Object {id}")),
                None => format!("Object {id} (removed)"),
            },
        }
    }

    /// Placed objects moved by the Timeline at `places`, for the view.
    fn show_objects(&mut self, places: &[(Target, Place)]) {
        let moves: Vec<Instance> = places
            .iter()
            .filter_map(|(t, p)| match t {
                Target::Object(id) => self.scatter.placements.get(*id).map(|i| Instance {
                    x: p.position.x,
                    z: p.position.z,
                    sink: self.terrain.sample(p.position.x, p.position.z) - p.position.y,
                    yaw: p.turn.to_radians(),
                    scale: p.size,
                    ..*i
                }),
                Target::Character(_) => None,
            })
            .collect();
        if moves != self.scatter.timeline_moves {
            self.scatter.timeline_moves = moves;
            self.scatter.objects_dirty = true;
        }
    }

    /// Run every frame in the 3D view: move the play head, show the
    /// character, and in shot view set the camera.
    pub fn timeline_frame(&mut self, ui: &eframe::egui::Ui, dt: f32, flying: bool) {
        self.finish_timeline_drag(ui.input(|i| i.pointer.any_down()));
        if self.mode != Mode::Animate {
            self.chars.timeline = None;
            self.leave_shot_view();
            if self.tl.job.is_none() {
                self.show_objects(&[]);
            }
            return;
        }
        let length = self.tl.seq.length;
        if self.tl.play.advance(dt, length) || self.tl.play.playing {
            ui.ctx().request_repaint();
        }
        let t = self.tl.play.time;
        self.show_timeline_at(t);

        if self.tl.look != LookThrough::ShotCamera {
            return;
        }
        let Some((_, pose)) = self.timeline_sample(t).shot else {
            return;
        };
        if self.tl.free_camera.is_none() {
            self.tl.free_camera = Some(self.camera.clone());
        }
        let wanted = camera_from_pose(&pose, &self.camera);
        if let Some(shown) = self.tl.shot_shown {
            let was = camera_from_pose(&shown, &self.camera);
            if !same_view(&was, &self.camera) || flying {
                // The user flew the shot camera: keep their view until they
                // key it or go back to the shot.
                self.tl.moved_not_keyed = true;
            }
        }
        if self.tl.moved_not_keyed && !self.tl.play.playing {
            return;
        }
        self.tl.moved_not_keyed = false;
        self.camera = wanted;
        self.tl.shot_shown = Some(pose);
    }

    /// Back to the free camera, where the user left it.
    pub fn leave_shot_view(&mut self) {
        if let Some(cam) = self.tl.free_camera.take() {
            self.camera = cam;
        }
        self.tl.shot_shown = None;
        self.tl.moved_not_keyed = false;
    }

    pub fn set_look_through(&mut self, look: LookThrough) {
        if look == self.tl.look {
            return;
        }
        self.tl.look = look;
        if look == LookThrough::FreeView {
            self.leave_shot_view();
            self.message = "Looking through the free camera. Camera tracks show as markers.".into();
        } else if self.tl.seq.camera_count() == 0 {
            self.message = "There is no camera track yet. Add one in the Inspector.".into();
        } else {
            self.message = "Looking through the shot camera. Moving the view does not change a key until you press Key camera.".into();
        }
    }

    /// Move the play head (snapped to a frame), stopping playback.
    pub fn seek(&mut self, time: f32) {
        self.tl.play.time = self.tl.seq.snap(time);
        self.tl.play.playing = false;
        self.tl.moved_not_keyed = false;
    }

    pub fn step_frames(&mut self, frames: i32) {
        let fps = self.tl.seq.fps.max(1) as f32;
        let frame = (self.tl.play.time * fps).round() + frames as f32;
        self.seek(frame / fps);
    }

    pub fn toggle_play(&mut self) {
        let p = &mut self.tl.play;
        if !p.playing && p.time >= self.tl.seq.length - 1e-4 {
            p.time = 0.0;
        }
        p.playing = !p.playing;
        self.tl.moved_not_keyed = false;
    }

    /// The picked camera track, else the shot camera at the play head,
    /// else the first camera.
    pub fn focus_camera(&self) -> Option<u32> {
        let seq = &self.tl.seq;
        if let Some(id) = self.tl.picked.and_then(Picked::track)
            && matches!(
                seq.track(id).map(|t| &t.kind),
                Some(TrackKind::Camera { .. })
            )
        {
            return Some(id);
        }
        seq.shot_camera(self.tl.play.time)
            .or_else(|| seq.cameras().next().map(|t| t.id))
    }

    /// Key the camera track `id` at the play head from the current view.
    pub fn key_camera(&mut self, id: u32) {
        let t = self.tl.seq.snap(self.tl.play.time);
        let near = match self.tl.seq.track(id).map(|t| &t.kind) {
            Some(TrackKind::Camera { keys }) => keys.sample(t).map(|p| p.turn),
            _ => return,
        };
        let pose = pose_from_camera(&self.camera, near);
        let name = self
            .tl
            .seq
            .track(id)
            .map(|t| t.name.clone())
            .unwrap_or_default();
        self.timeline_change(format!("Keyed {name} at {}", secs(t)), |seq| {
            if let Some(TrackKind::Camera { keys }) = seq.track_mut(id).map(|t| &mut t.kind) {
                keys.set(t, pose, Ease::default());
            }
        });
        self.tl.shot_shown = Some(pose);
        self.tl.moved_not_keyed = false;
    }

    /// Add a camera track keyed from the current view. The first camera
    /// also gets a cut at 0 s, so the shot has a camera from the start.
    pub fn add_camera_track(&mut self) {
        let n = self.tl.seq.camera_count() + 1;
        let name = format!("Camera {n}");
        let t = self.tl.seq.snap(self.tl.play.time);
        let pose = pose_from_camera(&self.camera, None);
        let mut new_id = 0;
        self.timeline_change(format!("Added {name}"), |seq| {
            let mut keys = Channel::default();
            keys.set(t, pose, Ease::default());
            new_id = seq.add_track(name.clone(), TrackKind::Camera { keys });
            if seq.cuts.is_empty() {
                seq.set_cut(0.0, new_id);
            }
        });
        self.tl.picked = Some(Picked::Track(new_id));
    }

    pub fn add_place_track(&mut self) {
        if self.tl.seq.track_for(&CHARACTER, false).is_some() {
            self.message = "The character already has a position track.".into();
            return;
        }
        let name = self.character_name();
        let t = self.tl.seq.snap(self.tl.play.time);
        let place = self.default_place();
        let mut new_id = 0;
        self.timeline_change(format!("Added {name}: position"), |seq| {
            let mut keys = Channel::default();
            keys.set(t, place, Ease::default());
            new_id = seq.add_track(
                format!("{name}: position"),
                TrackKind::Place {
                    target: CHARACTER,
                    keys,
                },
            );
        });
        self.tl.picked = Some(Picked::Track(new_id));
    }

    /// The one placed object picked with the Select tool, if exactly one is.
    pub fn picked_object(&self) -> Option<u64> {
        match self.selection.ids(ItemKind::Object)[..] {
            [id] => self.scatter.placements.get(id).map(|_| id),
            _ => None,
        }
    }

    /// A position track for the placed object picked with the Select tool.
    pub fn add_object_track(&mut self) {
        let Some(id) = self.picked_object() else {
            self.message = "Pick one placed object with the Select tool first.".into();
            return;
        };
        let target = Target::Object(id);
        let name = self.target_name(&target);
        if self.tl.seq.track_for(&target, false).is_some() {
            self.message = format!("{name} already has a position track.");
            return;
        }
        let Some(place) = self.home_place(&target) else {
            return;
        };
        let t = self.tl.seq.snap(self.tl.play.time);
        let mut new_id = 0;
        self.timeline_change(format!("Added {name}: position"), |seq| {
            let mut keys = Channel::default();
            keys.set(t, place, Ease::default());
            new_id = seq.add_track(
                format!("{name}: position"),
                TrackKind::Place { target, keys },
            );
        });
        self.tl.picked = Some(Picked::Track(new_id));
    }

    pub fn add_clips_track(&mut self) {
        if self.tl.seq.track_for(&CHARACTER, true).is_some() {
            self.message = "The character already has a clips track.".into();
            return;
        }
        let name = self.character_name();
        let mut new_id = 0;
        self.timeline_change(format!("Added {name}: clips"), |seq| {
            new_id = seq.add_track(
                format!("{name}: clips"),
                TrackKind::Clips {
                    target: CHARACTER,
                    strips: Vec::new(),
                },
            );
        });
        self.tl.picked = Some(Picked::Track(new_id));
    }

    pub fn add_scene_track(&mut self) {
        if self.tl.seq.scene_track().is_some() {
            self.message = "There is already a Weather track.".into();
            return;
        }
        let t = self.tl.seq.snap(self.tl.play.time);
        let settings = settings_from_weather(&self.weather);
        let mut new_id = 0;
        self.timeline_change("Added Weather track", |seq| {
            let mut keys = Channel::default();
            keys.set(t, settings, Ease::default());
            new_id = seq.add_track("Weather", TrackKind::Scene { keys });
        });
        self.tl.picked = Some(Picked::Track(new_id));
    }

    pub fn character_name(&self) -> String {
        self.chars
            .doc
            .character
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Character".into())
    }

    /// Remove what is picked: a key, a clip strip, a cut or a whole track.
    pub fn remove_picked(&mut self) {
        let Some(picked) = self.tl.picked else {
            self.message = "Nothing is picked on the Timeline.".into();
            return;
        };
        match picked {
            Picked::Item { track, index } => {
                let what = self.item_name(track, index);
                self.timeline_change(format!("Removed {what}"), |seq| {
                    if let Some(t) = seq.track_mut(track) {
                        t.remove_item(index);
                    }
                });
                self.tl.picked = Some(Picked::Track(track));
            }
            Picked::Cut(i) => {
                let Some(cut) = self.tl.seq.cuts.get(i).copied() else {
                    return;
                };
                self.timeline_change(
                    format!("Removed the camera cut at {}", secs(cut.time)),
                    |seq| {
                        seq.cuts.remove(i);
                    },
                );
                self.tl.picked = None;
            }
            Picked::Track(id) => {
                let name = self
                    .tl
                    .seq
                    .track(id)
                    .map(|t| t.name.clone())
                    .unwrap_or_default();
                self.timeline_change(format!("Removed track {name}"), |seq| {
                    seq.remove_track(id);
                });
                self.tl.picked = None;
            }
        }
    }

    /// "the key at 2.00 s on Camera 1" or "the Walk strip".
    pub fn item_name(&self, track: u32, index: usize) -> String {
        let Some(t) = self.tl.seq.track(track) else {
            return "the item".into();
        };
        if let TrackKind::Clips { strips, .. } = &t.kind {
            return strips
                .get(index)
                .map(|s| format!("the {} strip", s.clip))
                .unwrap_or_else(|| "the strip".into());
        }
        let time = t.key_times().get(index).copied().unwrap_or(0.0);
        format!("the key at {} on {}", secs(time), t.name)
    }

    /// Set the ease of a key, as one History line.
    pub fn set_key_ease(&mut self, track: u32, index: usize, ease: Ease) {
        self.timeline_change(
            format!("Set {} to {}", self.item_name(track, index), ease.label()),
            |seq| {
                if let Some(t) = seq.track_mut(track) {
                    t.set_ease(index, ease);
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_keys_round_trip() {
        let mut w = WeatherSettings {
            time_of_day: 19.5,
            rain: 0.7,
            wind_from: 300.0,
            ..WeatherSettings::default()
        };
        let s = settings_from_weather(&w);
        assert_eq!(weather_from_settings(&WeatherSettings::default(), &s), w);
        // Settings the track does not key come from the base weather.
        w.sunrise = 5.0;
        let back = weather_from_settings(&w, &Settings::new(Vec::new()));
        assert_eq!(back.sunrise, 5.0);
    }

    #[test]
    fn weather_keys_blend_the_short_way_round() {
        let a = settings_from_weather(&WeatherSettings {
            time_of_day: 23.0,
            ..WeatherSettings::default()
        });
        let b = settings_from_weather(&WeatherSettings {
            time_of_day: 1.0,
            ..WeatherSettings::default()
        });
        let mut ch = Channel::default();
        ch.set(0.0, a, Ease::Steady);
        ch.set(2.0, b, Ease::Steady);
        let mid = weather_from_settings(&WeatherSettings::default(), &ch.sample(1.0).unwrap());
        assert!(
            mid.time_of_day < 0.01 || mid.time_of_day > 23.99,
            "{}",
            mid.time_of_day
        );
    }
}
