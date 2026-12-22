//! The mixer: adds up every sound playing, as heard by one listener.
//!
//! The same mixer runs live in the editor (the app feeds it to the sound
//! card) and offline for movies ([`crate::render`]), so a movie sounds the
//! way the editor does.

use std::sync::Arc;

use crate::data::{RATE, SoundData};
use crate::dsp::soft_limit;
use crate::space::{Listener, Place, ear_gains};

/// Names one playing sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VoiceId(pub u64);

/// How a sound is to be played.
#[derive(Clone, Debug)]
pub struct Play {
    pub place: Place,
    /// 0 to 1.
    pub volume: f32,
    /// Starts again at the end (from `trim`); otherwise stops at the end.
    pub looping: bool,
    /// Seconds to wait before starting.
    pub delay: f32,
    /// Seconds into the sound to start from.
    pub trim: f32,
    /// Stop after this many seconds of playing. None: play to the end (or
    /// for ever when looping).
    pub length: Option<f32>,
    /// Seconds to fade in from silence.
    pub fade_in: f32,
    /// Seconds to fade out before `length` runs out.
    pub fade_out: f32,
    /// Seconds into the sound's own playing time to start at, for a Timeline
    /// strip that is already under way. Fades are counted from the strip's
    /// start, not from here.
    pub already: f32,
    /// How fast it plays: 1 as recorded, 2 an octave up and twice as fast,
    /// 0.5 an octave down, as Unity's AudioSource.pitch.
    pub pitch: f32,
}

impl Play {
    /// Play once, from a place, at full volume.
    pub fn once(place: Place) -> Self {
        Self {
            place,
            volume: 1.0,
            looping: false,
            delay: 0.0,
            trim: 0.0,
            length: None,
            fade_in: 0.0,
            fade_out: 0.0,
            already: 0.0,
            pitch: 1.0,
        }
    }

    /// Play for ever, from a place.
    pub fn looped(place: Place) -> Self {
        Self {
            looping: true,
            ..Self::once(place)
        }
    }
}

struct Voice {
    id: VoiceId,
    data: Arc<SoundData>,
    place: Place,
    looping: bool,
    /// Frames left to wait.
    delay: u64,
    /// Frame in `data` to read next.
    cursor: usize,
    /// First frame of the loop.
    loop_start: usize,
    /// Frames played so far, counted from the strip's start.
    played: u64,
    /// Total frames to play, if limited.
    length: Option<u64>,
    fade_in: u64,
    fade_out: u64,
    /// Volume now and where it is heading, and how much it may move per frame.
    gain: f32,
    target: f32,
    step: f32,
    /// Set when the voice is fading away to be removed.
    stopping: bool,
    /// Ear gains, worked out once per block.
    ears: [f32; 2],
    /// Frames of `data` a played frame moves on, and how far between two
    /// frames the voice is.
    pitch: f32,
    frac: f32,
}

impl Voice {
    fn finished(&self) -> bool {
        (self.stopping && self.gain <= 0.0)
            || self.length.is_some_and(|l| self.played >= l)
            || (!self.looping && self.cursor >= self.data.len() && self.delay == 0)
    }

    fn envelope(&self) -> f32 {
        let mut e = 1.0;
        if self.fade_in > 0 && self.played < self.fade_in {
            e *= self.played as f32 / self.fade_in as f32;
        }
        if let Some(l) = self.length
            && self.fade_out > 0
        {
            let left = l.saturating_sub(self.played);
            if left < self.fade_out {
                e *= left as f32 / self.fade_out as f32;
            }
        }
        e
    }
}

fn frames(seconds: f32) -> u64 {
    (seconds.max(0.0) as f64 * RATE as f64).round() as u64
}

/// Adds up every voice. Not thread-safe by itself: the app keeps it behind
/// a lock shared with the sound card.
pub struct Mixer {
    voices: Vec<Voice>,
    next: u64,
    /// 0 to 1, applied after every voice.
    pub master: f32,
    pub listener: Listener,
}

impl Default for Mixer {
    fn default() -> Self {
        Self::new()
    }
}

impl Mixer {
    pub fn new() -> Self {
        Self {
            voices: Vec::new(),
            next: 1,
            master: 1.0,
            listener: Listener::default(),
        }
    }

    /// Starts a sound. Returns its id, for changing or stopping it later.
    pub fn play(&mut self, data: Arc<SoundData>, play: Play) -> VoiceId {
        let id = VoiceId(self.next);
        self.next += 1;
        let loop_start = (frames(play.trim) as usize).min(data.len());
        let already = frames(play.already);
        let mut cursor = loop_start as u64 + already;
        if play.looping {
            let span = (data.len() - loop_start).max(1) as u64;
            cursor = loop_start as u64 + already % span;
        }
        let fade_in = frames(play.fade_in);
        let gain = play.volume.clamp(0.0, 1.0);
        self.voices.push(Voice {
            id,
            data,
            place: play.place,
            looping: play.looping,
            delay: frames(play.delay),
            cursor: cursor as usize,
            loop_start,
            played: already,
            length: play.length.map(frames),
            fade_in,
            fade_out: frames(play.fade_out),
            gain,
            target: gain,
            step: 1.0,
            stopping: false,
            ears: [0.0; 2],
            pitch: pitch_of(play.pitch),
            frac: 0.0,
        });
        id
    }

    /// Whether a voice is still playing (or waiting to start).
    pub fn is_playing(&self, id: VoiceId) -> bool {
        self.voices.iter().any(|v| v.id == id && !v.stopping)
    }

    /// How many voices are playing.
    pub fn count(&self) -> usize {
        self.voices.len()
    }

    /// Moves a voice's volume to `volume` over `seconds` (0: at once).
    pub fn set_volume(&mut self, id: VoiceId, volume: f32, seconds: f32) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
            v.target = volume.clamp(0.0, 1.0);
            v.step = step_for(seconds);
        }
    }

    /// Plays a voice faster or slower from now on (see [`Play::pitch`]).
    pub fn set_pitch(&mut self, id: VoiceId, pitch: f32) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
            v.pitch = pitch_of(pitch);
        }
    }

    pub fn set_place(&mut self, id: VoiceId, place: Place) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
            v.place = place;
        }
    }

    /// Fades a voice out over `seconds`, then removes it.
    pub fn stop(&mut self, id: VoiceId, seconds: f32) {
        if let Some(v) = self.voices.iter_mut().find(|v| v.id == id) {
            v.stopping = true;
            v.target = 0.0;
            v.step = step_for(seconds);
        }
    }

    /// Fades every voice out over `seconds`.
    pub fn stop_all(&mut self, seconds: f32) {
        let ids: Vec<_> = self.voices.iter().map(|v| v.id).collect();
        for id in ids {
            self.stop(id, seconds);
        }
    }

    /// Removes every voice at once.
    pub fn clear(&mut self) {
        self.voices.clear();
    }

    /// Fills `out` with the next frames, replacing what was there.
    pub fn mix(&mut self, out: &mut [[f32; 2]]) {
        for f in out.iter_mut() {
            *f = [0.0, 0.0];
        }
        let listener = self.listener;
        for v in &mut self.voices {
            v.ears = ear_gains(v.place, &listener);
        }
        for v in &mut self.voices {
            for f in out.iter_mut() {
                if v.delay > 0 {
                    v.delay -= 1;
                    continue;
                }
                if v.finished() {
                    break;
                }
                if v.cursor >= v.data.len() {
                    if v.looping && v.data.len() > v.loop_start {
                        v.cursor = v.loop_start;
                    } else {
                        break;
                    }
                }
                // Glide the volume.
                if v.gain != v.target {
                    if v.gain < v.target {
                        v.gain = (v.gain + v.step).min(v.target);
                    } else {
                        v.gain = (v.gain - v.step).max(v.target);
                    }
                }
                let mut s = v.data.frames[v.cursor];
                if v.frac > 0.0 {
                    // Between two frames: the next one, or the loop's start.
                    let next = match v.data.frames.get(v.cursor + 1) {
                        Some(n) => *n,
                        None if v.looping => v.data.frames[v.loop_start.min(v.cursor)],
                        None => [0.0, 0.0],
                    };
                    s = [
                        s[0] + (next[0] - s[0]) * v.frac,
                        s[1] + (next[1] - s[1]) * v.frac,
                    ];
                }
                let g = v.gain * v.envelope();
                f[0] += s[0] * g * v.ears[0];
                f[1] += s[1] * g * v.ears[1];
                v.frac += v.pitch;
                let whole = v.frac.floor();
                v.cursor += whole as usize;
                v.frac -= whole;
                v.played += 1;
            }
        }
        self.voices.retain(|v| !v.finished());
        let m = self.master.clamp(0.0, 1.0);
        for f in out.iter_mut() {
            f[0] = soft_limit(f[0] * m);
            f[1] = soft_limit(f[1] * m);
        }
    }
}

/// A usable pitch: Unity allows -3 to 3, and backwards isn't played here.
fn pitch_of(pitch: f32) -> f32 {
    if pitch.is_finite() {
        pitch.clamp(0.01, 3.0)
    } else {
        1.0
    }
}

fn step_for(seconds: f32) -> f32 {
    let n = frames(seconds);
    if n == 0 { 1.0 } else { 1.0 / n as f32 }
}
