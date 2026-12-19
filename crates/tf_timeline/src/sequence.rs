//! A sequence: tracks of keys and clips over time, and what they add up to
//! at any moment.

use crate::channel::{CameraPose, Channel, Place, SAME_TIME, Settings};
use crate::pose::PoseKey;
use crate::sound::SoundStrip;
use serde::{Deserialize, Serialize};

/// What an object or character track moves.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Target {
    /// A character, by its id in the scene (0 while there is only one).
    Character(u64),
    /// A placed object, by its id (`tf_scatter` instance id).
    Object(u64),
}

/// One animation clip placed on a character's track.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Strip {
    /// The clip's name in the character (`tf_anim::Clip::name`).
    pub clip: String,
    /// Seconds on the timeline where the strip starts.
    pub start: f32,
    /// How long the strip lasts on the timeline, seconds.
    pub length: f32,
    /// Seconds into the clip where the strip begins (trims the start).
    pub clip_in: f32,
    /// 1 = normal speed, 2 = twice as fast.
    pub speed: f32,
    /// Starts the clip again when it reaches its end. Otherwise holds the
    /// last frame.
    pub looping: bool,
    /// Seconds to fade in from the pose before (or from the clip before,
    /// when the strips overlap: then the overlap is the fade).
    pub blend_in: f32,
    /// Seconds to fade out at the end, when no strip follows.
    pub blend_out: f32,
}

impl Strip {
    pub fn new(clip: &str, start: f32, length: f32, looping: bool) -> Self {
        Self {
            clip: clip.into(),
            start,
            length: length.max(SAME_TIME),
            clip_in: 0.0,
            speed: 1.0,
            looping,
            blend_in: 0.0,
            blend_out: 0.0,
        }
    }

    pub fn end(&self) -> f32 {
        self.start + self.length
    }

    pub fn contains(&self, time: f32) -> bool {
        time >= self.start && time < self.end()
    }

    /// Time inside the clip for timeline `time`. `clip_length` is the
    /// clip's own length in seconds.
    pub fn clip_time(&self, time: f32, clip_length: f32) -> f32 {
        let t = self.clip_in + (time - self.start).max(0.0) * self.speed;
        if clip_length <= 0.0 {
            0.0
        } else if self.looping {
            t.rem_euclid(clip_length)
        } else {
            t.clamp(0.0, clip_length - 1e-5)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TrackKind {
    /// A camera. Shots use it through camera cuts.
    Camera { keys: Channel<CameraPose> },
    /// Where an object or a character stands.
    Place {
        target: Target,
        keys: Channel<Place>,
    },
    /// Animation clips played on a character.
    Clips { target: Target, strips: Vec<Strip> },
    /// Scene settings such as the sun, fog and weather.
    Scene { keys: Channel<Settings> },
    /// A character's bone turns over time.
    Pose {
        target: Target,
        keys: Channel<PoseKey>,
    },
    /// Sounds placed in time: music, voices and sound effects.
    Sound { strips: Vec<SoundStrip> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    /// Stays the same while the track exists and is never reused.
    pub id: u32,
    /// What the user sees ("Camera 1", "Person: clips").
    pub name: String,
    pub kind: TrackKind,
}

impl Track {
    /// Times of every key or strip edge on this track, for snapping and drawing.
    pub fn key_times(&self) -> Vec<f32> {
        match &self.kind {
            TrackKind::Camera { keys } => keys.times().collect(),
            TrackKind::Place { keys, .. } => keys.times().collect(),
            TrackKind::Scene { keys } => keys.times().collect(),
            TrackKind::Pose { keys, .. } => keys.times().collect(),
            TrackKind::Clips { strips, .. } => {
                strips.iter().flat_map(|s| [s.start, s.end()]).collect()
            }
            TrackKind::Sound { strips } => {
                strips.iter().flat_map(|s| [s.start, s.end()]).collect()
            }
        }
    }

    pub fn key_count(&self) -> usize {
        match &self.kind {
            TrackKind::Camera { keys } => keys.len(),
            TrackKind::Place { keys, .. } => keys.len(),
            TrackKind::Scene { keys } => keys.len(),
            TrackKind::Pose { keys, .. } => keys.len(),
            TrackKind::Clips { strips, .. } => strips.len(),
            TrackKind::Sound { strips } => strips.len(),
        }
    }

    /// Remove the key or strip at `index`.
    pub fn remove_item(&mut self, index: usize) -> bool {
        match &mut self.kind {
            TrackKind::Camera { keys } => keys.remove(index).is_some(),
            TrackKind::Place { keys, .. } => keys.remove(index).is_some(),
            TrackKind::Scene { keys } => keys.remove(index).is_some(),
            TrackKind::Pose { keys, .. } => keys.remove(index).is_some(),
            TrackKind::Clips { strips, .. } => (index < strips.len())
                .then(|| strips.remove(index))
                .is_some(),
            TrackKind::Sound { strips } => (index < strips.len())
                .then(|| strips.remove(index))
                .is_some(),
        }
    }

    /// Move the key at `index` (or the start of the strip) to `time`.
    /// Returns its new index.
    pub fn move_item(&mut self, index: usize, time: f32) -> Option<usize> {
        let time = time.max(0.0);
        match &mut self.kind {
            TrackKind::Camera { keys } => keys.move_key(index, time),
            TrackKind::Place { keys, .. } => keys.move_key(index, time),
            TrackKind::Scene { keys } => keys.move_key(index, time),
            TrackKind::Pose { keys, .. } => keys.move_key(index, time),
            TrackKind::Clips { strips, .. } => {
                strips.get_mut(index)?.start = time;
                let moved = strips.remove(index);
                let i = strips.partition_point(|s| s.start <= time);
                strips.insert(i, moved);
                Some(i)
            }
            TrackKind::Sound { strips } => {
                strips.get_mut(index)?.start = time;
                let moved = strips.remove(index);
                let i = strips.partition_point(|s| s.start <= time);
                strips.insert(i, moved);
                Some(i)
            }
        }
    }

    /// Set the ease of the key at `index`. Strips have no ease.
    pub fn set_ease(&mut self, index: usize, ease: crate::Ease) -> bool {
        let slot = match &mut self.kind {
            TrackKind::Camera { keys } => keys.keys.get_mut(index).map(|k| &mut k.ease),
            TrackKind::Place { keys, .. } => keys.keys.get_mut(index).map(|k| &mut k.ease),
            TrackKind::Scene { keys } => keys.keys.get_mut(index).map(|k| &mut k.ease),
            TrackKind::Pose { keys, .. } => keys.keys.get_mut(index).map(|k| &mut k.ease),
            TrackKind::Clips { .. } | TrackKind::Sound { .. } => None,
        };
        slot.map(|s| *s = ease).is_some()
    }

    pub fn ease_of(&self, index: usize) -> Option<crate::Ease> {
        match &self.kind {
            TrackKind::Camera { keys } => keys.keys.get(index).map(|k| k.ease),
            TrackKind::Place { keys, .. } => keys.keys.get(index).map(|k| k.ease),
            TrackKind::Scene { keys } => keys.keys.get(index).map(|k| k.ease),
            TrackKind::Pose { keys, .. } => keys.keys.get(index).map(|k| k.ease),
            TrackKind::Clips { .. } | TrackKind::Sound { .. } => None,
        }
    }
}

/// From `time`, show the shot from camera track `camera` until the next cut.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cut {
    pub time: f32,
    pub camera: u32,
}

/// A clip playing at some moment, and how strongly.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipWeight {
    pub clip: String,
    /// Seconds into the clip.
    pub time: f32,
    /// 0..1. Apply strips in order; each blends over what came before.
    pub weight: f32,
}

/// Everything the timeline says at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sample {
    /// The camera the shot is seen through, by track id, and its view.
    pub shot: Option<(u32, CameraPose)>,
    pub cameras: Vec<(u32, CameraPose)>,
    pub places: Vec<(Target, Place)>,
    pub clips: Vec<(Target, Vec<ClipWeight>)>,
    /// None when no scene settings are keyed.
    pub settings: Option<Settings>,
    /// Keyed bone turns, by character.
    pub poses: Vec<(Target, PoseKey)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sequence {
    pub name: String,
    /// Seconds.
    pub length: f32,
    /// Frames per second for playback snapping and render out.
    pub fps: u32,
    pub tracks: Vec<Track>,
    /// Sorted by time.
    pub cuts: Vec<Cut>,
    next_id: u32,
}

impl Default for Sequence {
    fn default() -> Self {
        Self {
            name: "Shot 1".into(),
            length: 10.0,
            fps: 30,
            tracks: Vec::new(),
            cuts: Vec::new(),
            next_id: 1,
        }
    }
}

impl Sequence {
    pub fn add_track(&mut self, name: impl Into<String>, kind: TrackKind) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.tracks.push(Track {
            id,
            name: name.into(),
            kind,
        });
        id
    }

    pub fn track(&self, id: u32) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    pub fn track_mut(&mut self, id: u32) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|t| t.id == id)
    }

    /// Remove a track. Cuts to a removed camera go too.
    pub fn remove_track(&mut self, id: u32) -> Option<Track> {
        let i = self.tracks.iter().position(|t| t.id == id)?;
        self.cuts.retain(|c| c.camera != id);
        Some(self.tracks.remove(i))
    }

    pub fn cameras(&self) -> impl Iterator<Item = &Track> {
        self.tracks
            .iter()
            .filter(|t| matches!(t.kind, TrackKind::Camera { .. }))
    }

    pub fn camera_count(&self) -> usize {
        self.cameras().count()
    }

    pub fn scene_track(&self) -> Option<&Track> {
        self.tracks
            .iter()
            .find(|t| matches!(t.kind, TrackKind::Scene { .. }))
    }

    /// The track that moves `target`, of the place or the clips kind.
    pub fn track_for(&self, target: &Target, clips: bool) -> Option<&Track> {
        self.tracks.iter().find(|t| match &t.kind {
            TrackKind::Place { target: x, .. } => !clips && x == target,
            TrackKind::Clips { target: x, .. } => clips && x == target,
            _ => false,
        })
    }

    /// The Pose track of `target`, if it has one.
    pub fn pose_track_for(&self, target: &Target) -> Option<&Track> {
        self.tracks.iter().find(|t| match &t.kind {
            TrackKind::Pose { target: x, .. } => x == target,
            _ => false,
        })
    }

    /// Cut to `camera` at `time` (replaces a cut already there).
    pub fn set_cut(&mut self, time: f32, camera: u32) {
        self.cuts.retain(|c| (c.time - time).abs() >= SAME_TIME);
        let i = self.cuts.partition_point(|c| c.time < time);
        self.cuts.insert(i, Cut { time, camera });
    }

    /// The camera that is shown at `time`: the last cut at or before it,
    /// or the first cut before any cut, or the only camera when there are
    /// no cuts.
    pub fn shot_camera(&self, time: f32) -> Option<u32> {
        if let Some(c) = self.cuts.iter().rev().find(|c| c.time <= time + SAME_TIME) {
            return Some(c.camera);
        }
        if let Some(c) = self.cuts.first() {
            return Some(c.camera);
        }
        self.cameras().next().map(|t| t.id)
    }

    /// Cuts as (camera, start, end) shots, covering 0..length.
    pub fn shots(&self) -> Vec<(u32, f32, f32)> {
        let mut out: Vec<(u32, f32, f32)> = Vec::new();
        let first = match self.shot_camera(0.0) {
            Some(c) => c,
            None => return out,
        };
        out.push((first, 0.0, self.length));
        for c in self
            .cuts
            .iter()
            .filter(|c| c.time > SAME_TIME && c.time < self.length)
        {
            if let Some(last) = out.last_mut() {
                last.2 = c.time;
            }
            out.push((c.camera, c.time, self.length));
        }
        out.retain(|s| s.2 - s.1 > SAME_TIME);
        out
    }

    /// Time of frame `frame`.
    pub fn frame_time(&self, frame: u32) -> f32 {
        frame as f32 / self.fps.max(1) as f32
    }

    /// Number of frames a render makes (the last frame is at `length`).
    pub fn frame_count(&self) -> u32 {
        (self.length * self.fps.max(1) as f32).round() as u32 + 1
    }

    /// `time` moved to the nearest frame.
    pub fn snap(&self, time: f32) -> f32 {
        let fps = self.fps.max(1) as f32;
        ((time * fps).round() / fps).clamp(0.0, self.length)
    }

    /// What every track says at `time`. `clip_length` gives the length of a
    /// clip by target and name (None if the clip is missing).
    pub fn sample(&self, time: f32, clip_length: impl Fn(&Target, &str) -> Option<f32>) -> Sample {
        let mut out = Sample::default();
        for track in &self.tracks {
            match &track.kind {
                TrackKind::Camera { keys } => {
                    if let Some(v) = keys.sample(time) {
                        out.cameras.push((track.id, v));
                    }
                }
                TrackKind::Place { target, keys } => {
                    if let Some(v) = keys.sample(time) {
                        out.places.push((target.clone(), v));
                    }
                }
                TrackKind::Scene { keys } => {
                    if let Some(v) = keys.sample(time) {
                        out.settings = Some(v);
                    }
                }
                TrackKind::Clips { target, strips } => {
                    let list = strip_weights(strips, time, |name| clip_length(target, name));
                    out.clips.push((target.clone(), list));
                }
                TrackKind::Pose { target, keys } => {
                    if let Some(v) = keys.sample(time) {
                        out.poses.push((target.clone(), v));
                    }
                }
                // Sound is mixed by the editor and the movie render, not sampled here.
                TrackKind::Sound { .. } => {}
            }
        }
        out.shot = self
            .shot_camera(time)
            .and_then(|id| out.cameras.iter().find(|c| c.0 == id).copied());
        out
    }
}

/// Which strips play at `time`, in order, each with its weight.
pub fn strip_weights(
    strips: &[Strip],
    time: f32,
    clip_length: impl Fn(&str) -> Option<f32>,
) -> Vec<ClipWeight> {
    let mut sorted: Vec<&Strip> = strips.iter().collect();
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out = Vec::new();
    for (i, s) in sorted.iter().enumerate() {
        if !s.contains(time) {
            continue;
        }
        let Some(len) = clip_length(&s.clip) else {
            continue;
        };
        // Overlap with the strip before becomes this strip's fade in.
        let overlap_before = i
            .checked_sub(1)
            .map(|p| (sorted[p].end() - s.start).max(0.0))
            .unwrap_or(0.0);
        let fade_in = s.blend_in.max(overlap_before).min(s.length);
        // A strip that a later one overlaps hands over in the overlap: no
        // fade out of its own then, so the two cross-fade cleanly.
        let followed = sorted[i + 1..].iter().any(|n| n.start < s.end());
        let fade_out = if followed {
            0.0
        } else {
            s.blend_out.min(s.length)
        };
        let mut w = 1.0f32;
        if fade_in > 0.0 {
            w = w.min((time - s.start) / fade_in);
        }
        if fade_out > 0.0 {
            w = w.min((s.end() - time) / fade_out);
        }
        out.push(ClipWeight {
            clip: s.clip.clone(),
            time: s.clip_time(time, len),
            weight: w.clamp(0.0, 1.0),
        });
    }
    out
}

/// Where the play head is, and whether it moves.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Playback {
    pub time: f32,
    pub playing: bool,
    /// Go back to the start at the end instead of stopping.
    pub looping: bool,
}

impl Playback {
    /// Move on by `dt` seconds within `0..=length`. Stops at the end unless
    /// looping. Returns true when the time changed.
    pub fn advance(&mut self, dt: f32, length: f32) -> bool {
        if !self.playing || length <= 0.0 {
            return false;
        }
        let before = self.time;
        self.time += dt;
        if self.time > length {
            if self.looping {
                self.time = self.time.rem_euclid(length);
            } else {
                self.time = length;
                self.playing = false;
            }
        }
        self.time != before
    }
}
