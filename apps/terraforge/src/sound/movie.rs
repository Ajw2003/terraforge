//! A movie's sound, mixed offline before the first frame is rendered:
//! placed sounds, weather sound from the Timeline's weather, and the
//! Timeline's Sound tracks, heard from the shot camera at each moment.
//! The same mixer as the editor's, so the movie sounds as the editor does.

use std::sync::Arc;

use tf_sound::ambience::{self, Layer};
use tf_sound::{Mixer, Place, Play, SoundData, VoiceId, render};
use tf_weather::WeatherState;

use super::{listener_of, source_place};
use crate::app::EditorApp;
use crate::timeline::camera_from_pose;

impl EditorApp {
    /// The sound of a movie of frames `first..=last`, starting at `first`.
    pub fn movie_sound(&mut self, first: u32, last: u32) -> SoundData {
        let fps = self.tl.seq.fps.max(1) as f32;
        let start = first as f32 / fps;
        let seconds = (last + 1).saturating_sub(first) as f32 / fps;
        let mut mixer = Mixer::new();

        // Looping placed sounds, as if they had played since the start.
        let sources: Vec<_> = self
            .sound
            .doc
            .sources
            .iter()
            .filter(|s| s.looping && !s.sound.is_empty())
            .cloned()
            .collect();
        for s in sources {
            if let Ok(data) = self.sound.store.sound(&s.sound) {
                mixer.play(
                    data,
                    Play {
                        volume: s.volume,
                        already: start,
                        pitch: 1.0,
                        ..Play::looped(source_place(&s))
                    },
                );
            }
        }
        // Timeline sounds still to play from `start`.
        for (data, play) in self.timeline_plays(start) {
            mixer.play(data, play);
        }
        // Weather layers, their loudness set every 10 ms below.
        let ambience_on = self.sound.doc.ambience.on;
        let mut layers: Vec<(Layer, VoiceId)> = Vec::new();
        if ambience_on {
            for layer in Layer::ALL {
                let data: Arc<SoundData> =
                    match self.sound.doc.ambience.layer(layer).own_sound.clone() {
                        Some(name) => self
                            .sound
                            .store
                            .sound(&name)
                            .unwrap_or_else(|_| self.sound.made_loop(layer)),
                        None => self.sound.made_loop(layer),
                    };
                let id = mixer.play(
                    data,
                    Play {
                        volume: 0.0,
                        already: start,
                        pitch: 1.0,
                        ..Play::looped(Place::Everywhere)
                    },
                );
                layers.push((layer, id));
            }
        }

        let base = self
            .tl
            .free_camera
            .clone()
            .unwrap_or_else(|| self.camera.clone());
        let settings = self.sound.doc.ambience.clone();
        let mut first_block = true;
        render(mixer, seconds, |t, m| {
            let at = start + t;
            let cam = match self.timeline_sample(at).shot {
                Some((_, pose)) => camera_from_pose(&pose, &base),
                None => base.clone(),
            };
            let listener = listener_of(&cam);
            m.listener = listener;
            if !layers.is_empty() {
                let weather = WeatherState::compute(&self.weather_at(at), at);
                let levels = ambience::levels(&weather, self.water_nearness(listener.position));
                let gains = settings.gains(&levels);
                for (layer, id) in &layers {
                    // Glide as the editor does, but start at the right loudness.
                    let glide = if first_block { 0.0 } else { 1.0 };
                    m.set_volume(*id, gains.get(*layer), glide);
                }
            }
            first_block = false;
        })
    }
}
