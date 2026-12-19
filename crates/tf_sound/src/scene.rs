//! What a scene keeps about sound: placed sounds, weather sound settings,
//! the sound maker's current sound, and the sound files the scene uses.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tf_core::glam::Vec3;

use crate::ambience::AmbienceSettings;
use crate::data::{SoundData, decode};
use crate::maker::MakerSettings;
use crate::space::Falloff;

/// A sound placed in the world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundSource {
    /// Stays the same while the sound exists and is never reused.
    pub id: u64,
    /// What the user sees ("Campfire").
    pub name: String,
    /// The sound file it plays, by its name in the [`SoundStore`].
    pub sound: String,
    /// World position in metres.
    pub position: Vec3,
    /// 0 to 1.
    pub volume: f32,
    pub falloff: Falloff,
    /// On: plays all the time. Off: plays once when triggered.
    pub looping: bool,
}

impl Default for SoundSource {
    fn default() -> Self {
        Self {
            id: 0,
            name: "Sound".into(),
            sound: String::new(),
            position: Vec3::ZERO,
            volume: 0.8,
            falloff: Falloff::default(),
            looping: true,
        }
    }
}

/// The sound files a scene uses, by name ("campfire.ogg"), as the file's
/// own bytes. Saved inside the scene file, so it opens anywhere. Decoded
/// sounds are kept so each file is read only once.
#[derive(Clone, Debug, Default)]
pub struct SoundStore {
    files: BTreeMap<String, Arc<Vec<u8>>>,
    decoded: BTreeMap<String, Arc<SoundData>>,
}

impl PartialEq for SoundStore {
    fn eq(&self, other: &Self) -> bool {
        self.files == other.files
    }
}

impl SoundStore {
    /// Adds or replaces a file. Returns the name it is kept under.
    pub fn insert(&mut self, name: &str, bytes: Vec<u8>) -> String {
        let name = name.to_string();
        self.decoded.remove(&name);
        self.files.insert(name.clone(), Arc::new(bytes));
        name
    }

    /// A name not used yet, based on `name` ("rain.wav", "rain_2.wav").
    pub fn free_name(&self, name: &str) -> String {
        if !self.files.contains_key(name) {
            return name.to_string();
        }
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) => (s, format!(".{e}")),
            None => (name, String::new()),
        };
        (2..)
            .map(|i| format!("{stem}_{i}{ext}"))
            .find(|n| !self.files.contains_key(n))
            .unwrap_or_else(|| name.to_string())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.files.contains_key(name)
    }

    pub fn bytes(&self, name: &str) -> Option<&[u8]> {
        self.files.get(name).map(|b| b.as_slice())
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(|k| k.as_str())
    }

    pub fn remove(&mut self, name: &str) {
        self.files.remove(name);
        self.decoded.remove(name);
    }

    /// Keeps only the files `keep` says are still used.
    pub fn retain(&mut self, mut keep: impl FnMut(&str) -> bool) {
        self.files.retain(|k, _| keep(k));
        let files = &self.files;
        self.decoded.retain(|k, _| files.contains_key(k));
    }

    pub fn clear(&mut self) {
        self.files.clear();
        self.decoded.clear();
    }

    /// The decoded sound, read the first time it is asked for.
    pub fn sound(&mut self, name: &str) -> Result<Arc<SoundData>, String> {
        if let Some(d) = self.decoded.get(name) {
            return Ok(d.clone());
        }
        let bytes = self
            .files
            .get(name)
            .ok_or_else(|| format!("the sound {name} is missing from the scene"))?;
        let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
        let d = Arc::new(decode(bytes, ext.as_deref()).map_err(|e| format!("{name}: {e}"))?);
        self.decoded.insert(name.to_string(), d.clone());
        Ok(d)
    }
}

/// Everything about sound saved in a scene (the `sound` section), except
/// the file bytes, which go beside it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneSound {
    pub sources: Vec<SoundSource>,
    pub ambience: AmbienceSettings,
    /// The sound being made in the sound maker.
    pub maker: MakerSettings,
    /// Its name, used when it is saved to the Library.
    pub maker_name: String,
    next_id: u64,
}

impl Default for SceneSound {
    fn default() -> Self {
        Self {
            sources: Vec::new(),
            ambience: AmbienceSettings::default(),
            maker: MakerSettings::default(),
            maker_name: "pickup".into(),
            next_id: 1,
        }
    }
}

impl SceneSound {
    /// Adds a placed sound and returns its new id.
    pub fn add(&mut self, mut source: SoundSource) -> u64 {
        let id = self
            .next_id
            .max(self.sources.iter().map(|s| s.id + 1).max().unwrap_or(1));
        self.next_id = id + 1;
        source.id = id;
        self.sources.push(source);
        id
    }

    pub fn source(&self, id: u64) -> Option<&SoundSource> {
        self.sources.iter().find(|s| s.id == id)
    }

    pub fn source_mut(&mut self, id: u64) -> Option<&mut SoundSource> {
        self.sources.iter_mut().find(|s| s.id == id)
    }

    pub fn remove(&mut self, id: u64) -> Option<SoundSource> {
        let i = self.sources.iter().position(|s| s.id == id)?;
        Some(self.sources.remove(i))
    }

    /// Names of every sound file the placed sounds and weather layers use.
    pub fn used_sounds(&self) -> Vec<String> {
        let mut v: Vec<String> = self.sources.iter().map(|s| s.sound.clone()).collect();
        for l in crate::ambience::Layer::ALL {
            if let Some(n) = &self.ambience.layer(l).own_sound {
                v.push(n.clone());
            }
        }
        v.sort();
        v.dedup();
        v.retain(|n| !n.is_empty());
        v
    }
}
