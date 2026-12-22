//! Sound in the editor: placed sounds, weather sound, the Timeline's Sound
//! tracks while playing, previews, and the sound maker (Sound mode).
//!
//! Everything that makes or mixes sound is in the `tf_sound` crate. This
//! module keeps the scene's sound settings, records changes in the one
//! undo list, and once a frame tells the mixer what should be playing. The
//! mixer is shared with the sound card ([`out`]), which may be missing:
//! then everything works the same, silently.

pub mod export;
pub mod maker_ui;
pub mod movie;
pub mod out;
pub mod ui;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tf_core::glam::{Vec2, Vec3};
use tf_sound::ambience::{self, Layer, WaterNearness};
use tf_sound::{
    Falloff, Listener, Mixer, Place, Play, SceneSound, SoundData, SoundSource, SoundStore, VoiceId,
};
use tf_timeline::TrackKind;
use tf_water::WaterShape;
use tf_weather::WeatherState;

use crate::app::EditorApp;
use crate::history::Snapshot;
use crate::layout::Mode;

/// Folder, beside the app's other libraries, where the sound maker saves.
pub const SOUNDS_DIR: &str = "sounds";
/// Seconds sound takes to fade in when it starts, so nothing starts suddenly.
pub const FADE_IN: f32 = 1.0;
/// Points per second in a sound's loudness outline (for the Timeline).
pub const OUTLINE_PER_SECOND: f32 = 50.0;

/// A sound saved in the Library's sounds folder.
#[derive(Clone, Debug, PartialEq)]
pub struct LibrarySound {
    /// File name ("jump.wav").
    pub file: String,
    /// Settings saved beside it, when the sound maker made it.
    pub settings: Option<tf_sound::MakerSettings>,
}

/// Everything about sound the editor keeps between frames.
pub struct SoundState {
    /// Placed sounds, weather sound and the sound being made. Saved and undone.
    pub doc: SceneSound,
    /// The doc as last recorded in the history, to spot Inspector changes.
    pub(crate) committed: SceneSound,
    /// History line for the Inspector change in progress.
    pub edit_label: Option<String>,
    /// The sound files the scene uses. Grows; files nothing uses are left
    /// out when the scene is saved.
    pub store: SoundStore,
    /// Shared with the sound card.
    pub mixer: Arc<Mutex<Mixer>>,
    out: Option<out::SoundOut>,
    /// Tried to open the sound card (once a session, or after Sound in the
    /// editor is turned on again).
    out_tried: bool,
    /// Placed sounds playing: source id to (voice, sound file name).
    sources: BTreeMap<u64, (VoiceId, String)>,
    /// Weather layers playing, and which sound each uses (None: made one).
    layers: [Option<(VoiceId, Option<String>)>; 5],
    /// The made weather loops, made the first time they are needed.
    loops: [Option<Arc<SoundData>>; 5],
    /// Timeline sound voices, while the Timeline plays.
    timeline: Vec<VoiceId>,
    /// The play head last frame, to notice jumps while playing.
    timeline_last: Option<f32>,
    /// A preview playing (a placed sound, a Library sound or the maker).
    pub preview: Option<VoiceId>,
    /// Sound mode: the sound maker's state.
    pub maker: maker_ui::MakerState,
    /// Sounds in the Library's sounds folder.
    pub library: Vec<LibrarySound>,
    pub library_dir: PathBuf,
    /// Problems already told in Notices, so each is told once.
    told: Vec<String>,
    /// Loudness outlines of scene sounds, worked out once each.
    outlines: BTreeMap<String, Arc<Vec<f32>>>,
}

impl SoundState {
    pub fn new(work_dir: &Path) -> Self {
        let library_dir = work_dir.join(SOUNDS_DIR);
        let mut s = Self {
            doc: SceneSound::default(),
            committed: SceneSound::default(),
            edit_label: None,
            store: SoundStore::default(),
            mixer: Arc::new(Mutex::new(Mixer::new())),
            out: None,
            out_tried: false,
            sources: BTreeMap::new(),
            layers: Default::default(),
            loops: Default::default(),
            timeline: Vec::new(),
            timeline_last: None,
            preview: None,
            maker: maker_ui::MakerState::default(),
            library: Vec::new(),
            library_dir,
            told: Vec::new(),
            outlines: BTreeMap::new(),
        };
        s.refresh_library();
        s
    }

    /// After undo or redo, or opening a scene, put another doc in place.
    pub fn after_history_step(&mut self) {
        self.committed = self.doc.clone();
        self.edit_label = None;
        self.maker.sound = None;
    }

    /// A move handle drag on placed sounds was recorded by itself.
    pub fn after_drag(&mut self) {
        self.committed = self.doc.clone();
    }

    /// Runs `f` on the mixer. Does nothing if the lock is broken.
    pub fn with_mixer<R>(&self, f: impl FnOnce(&mut Mixer) -> R) -> Option<R> {
        self.mixer.lock().ok().map(|mut m| f(&mut m))
    }

    /// Stops everything at once (a new scene, sound turned off).
    pub fn silence(&mut self, seconds: f32) {
        self.with_mixer(|m| m.stop_all(seconds));
        self.sources.clear();
        self.layers = Default::default();
        self.timeline.clear();
        self.timeline_last = None;
        self.preview = None;
    }

    /// A scene sound's loudness outline, [`OUTLINE_PER_SECOND`] points a
    /// second, 0 to 1. None when the sound can't be read.
    pub fn outline(&mut self, name: &str) -> Option<Arc<Vec<f32>>> {
        if let Some(o) = self.outlines.get(name) {
            return Some(o.clone());
        }
        let data = self.store.sound(name).ok()?;
        let columns = ((data.seconds() * OUTLINE_PER_SECOND).ceil() as usize).max(1);
        let o = Arc::new(data.outline(columns));
        self.outlines.insert(name.to_string(), o.clone());
        Some(o)
    }

    /// The made loop for a weather layer.
    pub fn made_loop(&mut self, layer: Layer) -> Arc<SoundData> {
        self.loops[layer.index()]
            .get_or_insert_with(|| Arc::new(ambience::make_loop(layer)))
            .clone()
    }

    /// Reads the sounds folder again.
    pub fn refresh_library(&mut self) {
        let mut list = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.library_dir) {
            for e in rd.flatten() {
                let p = e.path();
                let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let ext = p
                    .extension()
                    .and_then(|x| x.to_str())
                    .map(|x| x.to_ascii_lowercase());
                if !ext.is_some_and(|x| tf_sound::EXTENSIONS.contains(&x.as_str())) {
                    continue;
                }
                let settings = std::fs::read_to_string(settings_path(&p))
                    .ok()
                    .and_then(|t| serde_json::from_str(&t).ok());
                list.push(LibrarySound {
                    file: name.to_string(),
                    settings,
                });
            }
        }
        list.sort_by_key(|a| a.file.to_lowercase());
        self.library = list;
    }

    /// Plays `data` as a preview, stopping any earlier preview.
    pub fn preview(&mut self, data: Arc<SoundData>, place: Place, volume: f32) {
        if let Some(p) = self.preview.take() {
            self.with_mixer(|m| m.stop(p, 0.02));
        }
        let play = Play {
            volume,
            fade_in: 0.005,
            ..Play::once(place)
        };
        self.preview = self.with_mixer(|m| m.play(data, play));
    }

    pub fn stop_preview(&mut self) {
        if let Some(p) = self.preview.take() {
            self.with_mixer(|m| m.stop(p, 0.05));
        }
    }

    /// Whether the preview is still playing.
    pub fn previewing(&self) -> bool {
        self.preview
            .is_some_and(|p| self.with_mixer(|m| m.is_playing(p)).unwrap_or(false))
    }

    /// Says `problem` in Notices, once.
    pub fn tell(&mut self, notices: &mut Vec<String>, problem: String) {
        if !self.told.contains(&problem) {
            self.told.push(problem.clone());
            notices.push(problem);
        }
    }
}

/// Where the settings of a Library sound are kept: beside it.
pub fn settings_path(sound: &Path) -> PathBuf {
    let mut s = sound.as_os_str().to_owned();
    s.push(".tfsound.json");
    PathBuf::from(s)
}

/// Who hears in the editor: the 3D view's camera.
pub fn listener_of(camera: &tf_core::FlyCamera) -> Listener {
    Listener::looking(camera.position, camera.forward())
}

/// A placed sound's place for the mixer.
pub fn source_place(s: &SoundSource) -> Place {
    Place::At(s.position, s.falloff.tidy())
}

/// Distance from `p` to the line from `a` to `b`, along the ground.
fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (a + ab * t).distance(p)
}

impl EditorApp {
    /// How near `at` is to a river and to a lake.
    pub fn water_nearness(&self, at: Vec3) -> WaterNearness {
        let p = Vec2::new(at.x, at.z);
        let mut river = f32::INFINITY;
        for body in &self.water.doc.bodies {
            if let WaterShape::River(r) = &body.shape {
                for w in r.points.windows(2) {
                    let half = (w[0].width + w[1].width) * 0.25;
                    river = river
                        .min((segment_distance(p, w[0].position, w[1].position) - half).max(0.0));
                }
                if let [only] = r.points.as_slice() {
                    river = river.min(only.position.distance(p));
                }
            }
        }
        let step = self.terrain.spacing();
        let mut lake = f32::INFINITY;
        for (_, _, shape) in self.water.lake_shapes() {
            let (x0, z0, x1, z1) = shape.bounds;
            let lo = Vec2::new(x0 as f32, z0 as f32) * step;
            let hi = Vec2::new(x1 as f32, z1 as f32) * step;
            let d = (p.max(lo).min(hi) - p).length();
            lake = lake.min(d);
        }
        WaterNearness {
            river: ambience::nearness(river),
            lake: ambience::nearness(lake),
        }
    }

    /// Once a frame: make what plays match the scene.
    pub fn sound_frame(&mut self) {
        if !self.settings.sound_on || cfg!(test) {
            if self.sound.out.is_some() || !self.sound.sources.is_empty() {
                self.sound.silence(0.0);
                self.sound.out = None;
                self.sound.out_tried = false;
            }
            // Nothing is heard, so nothing is kept playing either.
            self.sound.with_mixer(|m| m.clear());
            self.sound.preview = None;
            return;
        }
        if !self.sound.out_tried {
            self.sound.out_tried = true;
            match out::SoundOut::open(self.sound.mixer.clone()) {
                Ok(o) => self.sound.out = Some(o),
                Err(e) => {
                    let text = format!(
                        "Sound is off: {e}. Everything else works; movies still get their sound."
                    );
                    self.sound.tell(&mut self.notices, text);
                }
            }
        }
        let listener = listener_of(&self.camera);
        let master = self.settings.master_volume.clamp(0.0, 1.0);
        self.sound.with_mixer(|m| {
            m.listener = listener;
            m.master = master;
        });
        self.sync_placed_sounds();
        self.sync_weather_sound(listener.position);
        self.sync_timeline_sound();
    }

    /// Looping placed sounds play all the time; one-shots only on Preview.
    fn sync_placed_sounds(&mut self) {
        let wanted: Vec<SoundSource> = self
            .sound
            .doc
            .sources
            .iter()
            .filter(|s| s.looping && !s.sound.is_empty())
            .cloned()
            .collect();
        // Stop what is gone or changed sound.
        let stale: Vec<u64> = self
            .sound
            .sources
            .iter()
            .filter(|(id, (_, name))| !wanted.iter().any(|s| s.id == **id && s.sound == *name))
            .map(|(id, _)| *id)
            .collect();
        for id in stale {
            if let Some((v, _)) = self.sound.sources.remove(&id) {
                self.sound.with_mixer(|m| m.stop(v, 0.3));
            }
        }
        for s in wanted {
            if let Some((v, _)) = self.sound.sources.get(&s.id).cloned() {
                self.sound.with_mixer(|m| {
                    m.set_place(v, source_place(&s));
                    m.set_volume(v, s.volume, 0.1);
                });
                continue;
            }
            match self.sound.store.sound(&s.sound) {
                Ok(data) => {
                    let play = Play {
                        volume: s.volume,
                        fade_in: FADE_IN,
                        ..Play::looped(source_place(&s))
                    };
                    if let Some(v) = self.sound.with_mixer(|m| m.play(data, play)) {
                        self.sound.sources.insert(s.id, (v, s.sound.clone()));
                    }
                }
                Err(e) => {
                    let text = format!("The sound {} can't play: {e}.", s.name);
                    self.sound.tell(&mut self.notices, text);
                }
            }
        }
    }

    /// The five weather layers, at the loudness the weather says.
    fn sync_weather_sound(&mut self, at: Vec3) {
        let weather = WeatherState::compute(&self.shown_weather(), self.shown_clock());
        let levels = ambience::levels(&weather, self.water_nearness(at));
        let gains = self.sound.doc.ambience.gains(&levels);
        for layer in Layer::ALL {
            let i = layer.index();
            let own = self.sound.doc.ambience.layer(layer).own_sound.clone();
            let g = gains.get(layer);
            // Changed file: start again with the new one.
            if let Some((v, used)) = &self.sound.layers[i]
                && *used != own
            {
                let v = *v;
                self.sound.with_mixer(|m| m.stop(v, 0.5));
                self.sound.layers[i] = None;
            }
            match self.sound.layers[i] {
                Some((v, _)) => {
                    self.sound.with_mixer(|m| m.set_volume(v, g, 1.0));
                }
                None if g > 0.001 => {
                    let data = match &own {
                        Some(name) => match self.sound.store.sound(name) {
                            Ok(d) => d,
                            Err(e) => {
                                let text = format!(
                                    "Your own {} sound can't play ({e}), so the made one plays.",
                                    layer.label().to_lowercase()
                                );
                                self.sound.tell(&mut self.notices, text);
                                self.sound.made_loop(layer)
                            }
                        },
                        None => self.sound.made_loop(layer),
                    };
                    let play = Play {
                        volume: 0.0,
                        ..Play::looped(Place::Everywhere)
                    };
                    let v = self.sound.with_mixer(|m| {
                        let v = m.play(data, play);
                        // Glide up from silence.
                        m.set_volume(v, g, FADE_IN);
                        v
                    });
                    if let Some(v) = v {
                        self.sound.layers[i] = Some((v, own));
                    }
                }
                None => {}
            }
        }
    }

    /// The Timeline's Sound tracks play with the play head in Animate mode.
    fn sync_timeline_sound(&mut self) {
        let playing = self.mode == Mode::Animate && self.tl.play.playing && self.tl.job.is_none();
        let now = self.tl.play.time;
        if !playing {
            if !self.sound.timeline.is_empty() {
                let voices = std::mem::take(&mut self.sound.timeline);
                self.sound.with_mixer(|m| {
                    for v in voices {
                        m.stop(v, 0.05);
                    }
                });
            }
            self.sound.timeline_last = None;
            return;
        }
        // Started, looped back or jumped: schedule every strip again.
        let jumped = match self.sound.timeline_last {
            None => true,
            Some(last) => now < last - 0.01 || now > last + 0.5,
        };
        self.sound.timeline_last = Some(now);
        if !jumped {
            return;
        }
        let voices = std::mem::take(&mut self.sound.timeline);
        self.sound.with_mixer(|m| {
            for v in voices {
                m.stop(v, 0.03);
            }
        });
        let plays = self.timeline_plays(now);
        for (data, play) in plays {
            if let Some(v) = self.sound.with_mixer(|m| m.play(data, play)) {
                self.sound.timeline.push(v);
            }
        }
    }

    /// Every Timeline sound strip still to play from `now` (seconds on the
    /// Timeline), as what to play and how. Shared by playback and movies.
    pub fn timeline_plays(&mut self, now: f32) -> Vec<(Arc<SoundData>, Play)> {
        let strips: Vec<tf_timeline::SoundStrip> = self
            .tl
            .seq
            .tracks
            .iter()
            .flat_map(|t| match &t.kind {
                TrackKind::Sound { strips } => strips.clone(),
                _ => Vec::new(),
            })
            .filter(|s| s.end() > now && !s.sound.is_empty())
            .collect();
        let mut out = Vec::new();
        for s in strips {
            let data = match self.sound.store.sound(&s.sound) {
                Ok(d) => d,
                Err(e) => {
                    let text = format!("A sound on the Timeline can't play: {e}.");
                    self.sound.tell(&mut self.notices, text);
                    continue;
                }
            };
            let place = s
                .from
                .and_then(|id| self.sound.doc.source(id))
                .map_or(Place::Everywhere, source_place);
            out.push((
                data,
                Play {
                    place,
                    volume: s.volume,
                    looping: s.looping,
                    delay: (s.start - now).max(0.0),
                    trim: s.trim,
                    length: Some(s.length),
                    fade_in: s.fade_in,
                    fade_out: s.fade_out,
                    already: (now - s.start).max(0.0),
                    pitch: 1.0,
                },
            ));
        }
        out
    }

    // ---- Changes ---------------------------------------------------------------

    /// Record an Inspector change once the mouse is let go, so one slider
    /// drag is one undo step.
    pub fn commit_sound_change(&mut self, ctx: &eframe::egui::Context) {
        if ctx.input(|i| i.pointer.any_down()) || self.sound.doc == self.sound.committed {
            return;
        }
        let label = self
            .sound
            .edit_label
            .take()
            .unwrap_or_else(|| "Changed the sound".into());
        let before = std::mem::replace(&mut self.sound.committed, self.sound.doc.clone());
        self.history.push(label.clone(), Snapshot::sound(before));
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    /// Make a change to the sound doc as one undo step right away.
    pub fn sound_step(&mut self, label: &str, f: impl FnOnce(&mut SceneSound)) {
        // Any slider change still under way becomes its own step first.
        if self.sound.doc != self.sound.committed {
            let l = self
                .sound
                .edit_label
                .take()
                .unwrap_or_else(|| "Changed the sound".into());
            let before = std::mem::replace(&mut self.sound.committed, self.sound.doc.clone());
            self.history.push(l, Snapshot::sound(before));
        }
        let before = self.sound.doc.clone();
        f(&mut self.sound.doc);
        if self.sound.doc == before {
            return;
        }
        self.history.push(label, Snapshot::sound(before));
        self.sound.committed = self.sound.doc.clone();
        self.message = format!("{label}. Ctrl+Z undoes it.");
    }

    /// Reads a sound file into the scene's sounds. Returns its name there.
    pub fn bring_in_sound_file(&mut self, path: &Path) -> Result<String, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let file = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("sound.wav")
            .to_string();
        let ext = path
            .extension()
            .and_then(|x| x.to_str())
            .map(|x| x.to_ascii_lowercase());
        // Check it can be read before it goes in.
        tf_sound::decode(&bytes, ext.as_deref()).map_err(|e| format!("{file}: {e}"))?;
        // Same name and same bytes: reuse it.
        if self.sound.store.bytes(&file) == Some(bytes.as_slice()) {
            return Ok(file);
        }
        let name = self.sound.store.free_name(&file);
        Ok(self.sound.store.insert(&name, bytes))
    }

    /// A Library sound in the scene's sounds. Returns its name there.
    pub fn library_sound_to_scene(&mut self, file: &str) -> Result<String, String> {
        let path = self.sound.library_dir.join(file);
        self.bring_in_sound_file(&path)
    }

    /// Asks for a sound file. None when the user closes the window.
    pub fn pick_sound_file(&self) -> Option<PathBuf> {
        crate::file_dialog::FileDialog::new()
            .add_filter("Sound", &tf_sound::EXTENSIONS)
            .pick_file()
    }

    /// Adds a placed sound playing `sound` (a name in the scene's sounds)
    /// in front of the camera, picks it and records one undo step.
    pub fn add_placed_sound(&mut self, sound: &str) -> u64 {
        let name = Path::new(sound)
            .file_stem()
            .and_then(|s| s.to_str())
            .map(nice_name)
            .unwrap_or_else(|| "Sound".into());
        let ahead = self.camera.position + self.camera.forward() * 8.0;
        let ground = self
            .terrain
            .contains(ahead.x, ahead.z)
            .then(|| self.terrain.sample(ahead.x, ahead.z));
        let position = Vec3::new(ahead.x, ground.unwrap_or(ahead.y) + 1.0, ahead.z);
        let source = SoundSource {
            name: name.clone(),
            sound: sound.to_string(),
            position,
            falloff: Falloff::default(),
            ..Default::default()
        };
        let mut id = 0;
        self.sound_step(&format!("Placed the sound {name}"), |doc| {
            id = doc.add(source);
        });
        self.pick_sound(id);
        id
    }

    /// File > Bring in a sound: asks for a file and places it.
    pub fn bring_in_and_place_sound(&mut self) {
        let Some(path) = self.pick_sound_file() else {
            return;
        };
        match self.bring_in_sound_file(&path) {
            Ok(name) => {
                self.add_placed_sound(&name);
            }
            Err(e) => {
                self.message = format!("Could not bring in the sound. {e}");
                self.notices.push(self.message.clone());
            }
        }
    }

    pub fn remove_placed_sound(&mut self, id: u64) {
        let Some(name) = self.sound.doc.source(id).map(|s| s.name.clone()) else {
            return;
        };
        self.sound_step(&format!("Removed the sound {name}"), |doc| {
            doc.remove(id);
        });
        // Not a Model mode edit, so keep the model doc's record in step.
        self.models.doc.picked_sounds.remove(&id);
        self.models.committed.picked_sounds.remove(&id);
    }

    /// Picks a placed sound in Model mode, alone.
    pub fn pick_sound(&mut self, id: u64) {
        self.pick_thing(Some(crate::things::Thing::Sound(id)), false, false);
    }

    /// Plays a placed sound once, as heard from the camera.
    pub fn preview_placed_sound(&mut self, id: u64) {
        let Some(s) = self.sound.doc.source(id).cloned() else {
            return;
        };
        match self.sound.store.sound(&s.sound) {
            Ok(data) => {
                self.sound.preview(data, source_place(&s), s.volume);
                if !self.settings.sound_on {
                    self.message = "Sound in the editor is off (Settings > Sound).".into();
                }
            }
            Err(e) => self.message = format!("The sound can't play: {e}."),
        }
    }

    /// Ctrl+Shift+M: Sound in the editor on or off.
    pub fn toggle_editor_sound(&mut self) {
        self.settings.sound_on = !self.settings.sound_on;
        self.message = if self.settings.sound_on {
            "Sound in the editor is on. Ctrl+Shift+M turns it off.".into()
        } else {
            "Sound in the editor is off. Ctrl+Shift+M turns it on.".into()
        };
    }

    /// Before the scene is saved: only files something uses stay.
    pub fn used_sound_names(&self) -> Vec<String> {
        let mut names = self.sound.doc.used_sounds();
        for t in &self.tl.seq.tracks {
            if let TrackKind::Sound { strips } = &t.kind {
                names.extend(strips.iter().map(|s| s.sound.clone()));
            }
        }
        // Sounds the game rules play, by box or by C# PlaySound("...").
        let store: Vec<String> = self.sound.store.names().map(str::to_owned).collect();
        for wanted in self.logic.sounds_played() {
            if let Some(f) = tf_logic::find_sound(&wanted, store.iter().map(String::as_str)) {
                names.push(f.to_owned());
            }
        }
        names.sort();
        names.dedup();
        names.retain(|n| !n.is_empty() && self.sound.store.contains(n));
        names
    }
}

/// "campfire_night" to "Campfire night".
pub fn nice_name(stem: &str) -> String {
    let s = stem.replace(['_', '-'], " ");
    let mut c = s.trim().chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => "Sound".into(),
    }
}

#[cfg(test)]
mod tests;
