//! Keys over time for one value, and the values the timeline can key.

use crate::ease::Ease;
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Keys closer together than this (seconds) are the same key.
pub const SAME_TIME: f32 = 1e-4;

/// A value that can be blended between two keys. `t` is 0..1 (already eased).
pub trait Blend: Clone {
    fn blend(&self, other: &Self, t: f32) -> Self;
}

impl Blend for f32 {
    fn blend(&self, other: &Self, t: f32) -> Self {
        self + (other - self) * t
    }
}

impl Blend for Vec3 {
    fn blend(&self, other: &Self, t: f32) -> Self {
        self.lerp(*other, t)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key<T> {
    /// Seconds from the start of the sequence.
    pub time: f32,
    pub value: T,
    /// How the value travels from this key to the next one.
    pub ease: Ease,
}

/// Keys sorted by time. Before the first key the value is the first key's;
/// after the last key it stays at the last key's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(bound(serialize = "T: Serialize", deserialize = "T: Deserialize<'de>"))]
pub struct Channel<T> {
    pub keys: Vec<Key<T>>,
}

impl<T> Default for Channel<T> {
    fn default() -> Self {
        Self { keys: Vec::new() }
    }
}

impl<T: Blend> Channel<T> {
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Add a key, or replace the value of the key already at `time`
    /// (keeping its ease). Returns the key's index.
    pub fn set(&mut self, time: f32, value: T, ease: Ease) -> usize {
        if let Some(i) = self.find(time) {
            self.keys[i].value = value;
            return i;
        }
        let i = self.keys.partition_point(|k| k.time < time);
        self.keys.insert(i, Key { time, value, ease });
        i
    }

    /// Index of the key at `time`, if there is one.
    pub fn find(&self, time: f32) -> Option<usize> {
        self.keys
            .iter()
            .position(|k| (k.time - time).abs() < SAME_TIME)
    }

    pub fn remove(&mut self, index: usize) -> Option<Key<T>> {
        (index < self.keys.len()).then(|| self.keys.remove(index))
    }

    /// Move a key to a new time. A key already at that time is replaced.
    /// Returns the moved key's new index.
    pub fn move_key(&mut self, index: usize, time: f32) -> Option<usize> {
        let mut key = self.remove(index)?;
        key.time = time;
        if let Some(i) = self.find(time) {
            self.keys.remove(i);
        }
        let i = self.keys.partition_point(|k| k.time < time);
        self.keys.insert(i, key);
        Some(i)
    }

    /// The value at `time`, or None when there are no keys.
    pub fn sample(&self, time: f32) -> Option<T> {
        let first = self.keys.first()?;
        if time <= first.time {
            return Some(first.value.clone());
        }
        let next = self.keys.partition_point(|k| k.time <= time);
        if next >= self.keys.len() {
            return self.keys.last().map(|k| k.value.clone());
        }
        let (a, b) = (&self.keys[next - 1], &self.keys[next]);
        let gap = b.time - a.time;
        let u = if gap > 0.0 {
            (time - a.time) / gap
        } else {
            1.0
        };
        Some(a.value.blend(&b.value, a.ease.shape(u)))
    }

    /// The last key at or before `time`, and the first one after it.
    pub fn neighbours(&self, time: f32) -> (Option<usize>, Option<usize>) {
        let next = self.keys.partition_point(|k| k.time <= time + SAME_TIME);
        let prev = self.keys.iter().rposition(|k| k.time < time - SAME_TIME);
        (prev, (next < self.keys.len()).then_some(next))
    }

    pub fn times(&self) -> impl Iterator<Item = f32> + '_ {
        self.keys.iter().map(|k| k.time)
    }
}

/// Where a camera is and how it looks. Angles in degrees.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraPose {
    pub position: Vec3,
    /// Turn left/right, degrees. 0 looks toward -Z (the editor camera's yaw).
    /// Not wrapped, so a key at 350 then 370 turns 20 degrees, not 340.
    pub turn: f32,
    /// Look up (+) or down (-), degrees.
    pub tilt: f32,
    /// Vertical field of view, degrees. Same as Unity's Camera.fieldOfView.
    pub fov: f32,
}

impl Blend for CameraPose {
    fn blend(&self, o: &Self, t: f32) -> Self {
        Self {
            position: self.position.lerp(o.position, t),
            turn: self.turn.blend(&o.turn, t),
            tilt: self.tilt.blend(&o.tilt, t),
            fov: self.fov.blend(&o.fov, t),
        }
    }
}

impl CameraPose {
    /// Direction the camera looks, the same maths as `tf_core::FlyCamera`.
    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.turn.to_radians().sin_cos();
        let (sp, cp) = self.tilt.to_radians().sin_cos();
        Vec3::new(-sy * cp, sp, -cy * cp)
    }
}

/// Where an object or character stands. Angles in degrees.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub position: Vec3,
    /// Turn about +Y, degrees (glam `Quat::from_rotation_y` sign). Not wrapped.
    pub turn: f32,
    /// 1 = its own size.
    pub size: f32,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            turn: 0.0,
            size: 1.0,
        }
    }
}

impl Blend for Place {
    fn blend(&self, o: &Self, t: f32) -> Self {
        Self {
            position: self.position.lerp(o.position, t),
            turn: self.turn.blend(&o.turn, t),
            size: self.size.blend(&o.size, t),
        }
    }
}

/// `angle` moved by whole turns so it is as close as possible to `near`.
/// Keying 359 after 1 then turns 2 degrees, not 358.
pub fn nearest_angle(near: f32, angle: f32, full: f32) -> f32 {
    let d = (angle - near + full * 0.5).rem_euclid(full) - full * 0.5;
    near + d
}

/// One scene setting (sun height, time of day, fog...).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    /// The name in saved files (weather.json field names for weather).
    pub name: String,
    pub value: f32,
    /// The value goes round at this number (24 for hours, 360 for compass
    /// angles) and blends the short way round. 0 = does not go round.
    pub wrap: f32,
}

/// A set of scene settings keyed together, sorted by name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings(pub Vec<Setting>);

impl Settings {
    pub fn new(mut list: Vec<Setting>) -> Self {
        list.sort_by(|a, b| a.name.cmp(&b.name));
        list.dedup_by(|a, b| a.name == b.name);
        Self(list)
    }

    pub fn get(&self, name: &str) -> Option<f32> {
        self.0.iter().find(|s| s.name == name).map(|s| s.value)
    }
}

impl Blend for Settings {
    /// Settings found in both blend; a setting in only one keeps its value.
    fn blend(&self, o: &Self, t: f32) -> Self {
        let mut out = self.0.clone();
        for s in &mut out {
            if let Some(b) = o.0.iter().find(|b| b.name == s.name) {
                s.value = if s.wrap > 0.0 {
                    let to = nearest_angle(s.value, b.value, s.wrap);
                    (s.value + (to - s.value) * t).rem_euclid(s.wrap)
                } else {
                    s.value.blend(&b.value, t)
                };
            }
        }
        for b in &o.0 {
            if !out.iter().any(|s| s.name == b.name) {
                out.push(b.clone());
            }
        }
        Settings::new(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(keys: &[(f32, f32, Ease)]) -> Channel<f32> {
        let mut c = Channel::default();
        for &(t, v, e) in keys {
            c.set(t, v, e);
        }
        c
    }

    #[test]
    fn holds_before_first_and_after_last() {
        let c = ch(&[(1.0, 5.0, Ease::Steady), (2.0, 7.0, Ease::Steady)]);
        assert_eq!(c.sample(0.0), Some(5.0));
        assert_eq!(c.sample(9.0), Some(7.0));
        assert_eq!(c.sample(1.5), Some(6.0));
        assert_eq!(Channel::<f32>::default().sample(1.0), None);
    }

    #[test]
    fn keys_stay_sorted_and_replace_at_same_time() {
        let mut c = ch(&[(2.0, 1.0, Ease::Steady), (0.0, 0.0, Ease::Hold)]);
        assert_eq!(c.times().collect::<Vec<_>>(), [0.0, 2.0]);
        let i = c.set(2.0, 9.0, Ease::Smooth);
        assert_eq!((i, c.len(), c.keys[1].value), (1, 2, 9.0));
        assert_eq!(c.keys[1].ease, Ease::Steady, "replacing keeps the ease");
    }

    #[test]
    fn ease_belongs_to_the_segment_after_the_key() {
        let c = ch(&[
            (0.0, 0.0, Ease::Hold),
            (1.0, 10.0, Ease::Steady),
            (2.0, 20.0, Ease::Steady),
        ]);
        assert_eq!(c.sample(0.9), Some(0.0));
        assert_eq!(c.sample(1.0), Some(10.0));
        assert_eq!(c.sample(1.5), Some(15.0));
    }

    #[test]
    fn moving_a_key_over_another_replaces_it() {
        let mut c = ch(&[
            (0.0, 0.0, Ease::Steady),
            (1.0, 1.0, Ease::Steady),
            (2.0, 2.0, Ease::Steady),
        ]);
        let i = c.move_key(0, 2.0).unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!((c.keys[i].time, c.keys[i].value), (2.0, 0.0));
    }

    #[test]
    fn wrapping_settings_go_the_short_way() {
        let a = Settings::new(vec![Setting {
            name: "time_of_day".into(),
            value: 23.0,
            wrap: 24.0,
        }]);
        let b = Settings::new(vec![Setting {
            name: "time_of_day".into(),
            value: 1.0,
            wrap: 24.0,
        }]);
        let mid = a.blend(&b, 0.5).get("time_of_day").unwrap();
        assert!(mid.abs() < 1e-4 || (mid - 24.0).abs() < 1e-4, "{mid}");
        let q = a.blend(&b, 0.25).get("time_of_day").unwrap();
        assert!((q - 23.5).abs() < 1e-4, "{q}");
    }

    #[test]
    fn nearest_angle_picks_the_short_turn() {
        assert_eq!(nearest_angle(10.0, 350.0, 360.0), -10.0);
        assert_eq!(nearest_angle(350.0, 10.0, 360.0), 370.0);
        assert_eq!(nearest_angle(720.0, 5.0, 360.0), 725.0);
    }

    #[test]
    fn neighbours_skip_the_key_at_now() {
        let c = ch(&[
            (0.0, 0.0, Ease::Steady),
            (1.0, 1.0, Ease::Steady),
            (2.0, 2.0, Ease::Steady),
        ]);
        assert_eq!(c.neighbours(1.0), (Some(0), Some(2)));
        assert_eq!(c.neighbours(0.5), (Some(0), Some(1)));
        assert_eq!(c.neighbours(5.0), (Some(2), None));
    }
}
