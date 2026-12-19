//! Sounds on the Timeline: music, voices and sound effects placed in time.

use serde::{Deserialize, Serialize};

use crate::channel::SAME_TIME;

/// One sound placed on a Sound track.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundStrip {
    /// The sound's name in the scene's sounds (`tf_sound::SoundStore`).
    pub sound: String,
    /// Seconds on the timeline where it starts.
    pub start: f32,
    /// How long it lasts on the timeline, seconds.
    pub length: f32,
    /// Seconds into the sound where it begins (trims the start).
    pub trim: f32,
    /// 0 to 1.
    pub volume: f32,
    /// Seconds to fade in.
    pub fade_in: f32,
    /// Seconds to fade out at the end.
    pub fade_out: f32,
    /// Starts the sound again when it ends, until the strip ends.
    pub looping: bool,
    /// Plays from a placed sound's spot (by its id), heard with distance
    /// from the camera. None plays it everywhere, like music.
    pub from: Option<u64>,
}

impl Default for SoundStrip {
    fn default() -> Self {
        Self {
            sound: String::new(),
            start: 0.0,
            length: 1.0,
            trim: 0.0,
            volume: 1.0,
            fade_in: 0.0,
            fade_out: 0.0,
            looping: false,
            from: None,
        }
    }
}

impl SoundStrip {
    /// A strip that plays `sound` (of `seconds` length) once from `start`.
    pub fn new(sound: &str, start: f32, seconds: f32) -> Self {
        Self {
            sound: sound.into(),
            start: start.max(0.0),
            length: seconds.max(SAME_TIME),
            ..Default::default()
        }
    }

    pub fn end(&self) -> f32 {
        self.start + self.length
    }

    pub fn contains(&self, time: f32) -> bool {
        time >= self.start && time < self.end()
    }

    /// Loudness from the strip's fades at `time`, 0 to 1 (0 outside it).
    pub fn fade_gain(&self, time: f32) -> f32 {
        if !self.contains(time) {
            return 0.0;
        }
        let mut g = 1.0f32;
        if self.fade_in > 0.0 {
            g = g.min((time - self.start) / self.fade_in);
        }
        if self.fade_out > 0.0 {
            g = g.min((self.end() - time) / self.fade_out);
        }
        g.clamp(0.0, 1.0)
    }

    /// Seconds into the sound file at timeline `time`. `sound_length` is
    /// the file's own length. None when nothing plays (outside the strip, or
    /// past the end of a sound that doesn't loop).
    pub fn sound_time(&self, time: f32, sound_length: f32) -> Option<f32> {
        if !self.contains(time) || sound_length <= 0.0 {
            return None;
        }
        let t = self.trim + (time - self.start);
        if self.looping {
            let span = (sound_length - self.trim).max(SAME_TIME);
            Some(self.trim + (t - self.trim).rem_euclid(span))
        } else if t < sound_length {
            Some(t)
        } else {
            None
        }
    }
}
