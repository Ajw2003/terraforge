//! Sound for TerraForge.
//!
//! - [`data`]: a decoded sound, and reading WAV, OGG, MP3 and FLAC files.
//! - [`space`]: fade with distance ([`Falloff`]) and left-right placement.
//! - [`mixer`]: adds up every sound playing, for one listener.
//! - [`ambience`]: weather sound (rain, wind, water, birds, insects) that
//!   follows `tf_weather::WeatherState`.
//! - [`maker`]: the sound maker, which makes short game sounds from sliders.
//! - [`scene`]: what a scene keeps about sound.
//! - [`render`]: mixing offline, sample-exact, for movies.
//! - [`wav`]: writing WAV files.
//!
//! Nothing here opens a sound card or knows about windows, so all of it is
//! tested without a screen or speakers. The editor feeds [`Mixer::mix`] to
//! the sound card itself. Every sound is stereo at [`RATE`] samples a second.

pub mod ambience;
pub mod data;
pub mod dsp;
pub mod maker;
pub mod mixer;
pub mod render;
pub mod scene;
pub mod space;
pub mod wav;

pub use ambience::{AmbienceSettings, Layer, LayerSettings, Levels, WaterNearness};
pub use data::{RATE, SoundData, decode};
pub use maker::{MakerSettings, Preset, Slider, SliderGroup, Tone};
pub use mixer::{Mixer, Play, VoiceId};
pub use render::render;
pub use scene::{SceneSound, SoundSource, SoundStore};
pub use space::{Falloff, Listener, Place, ear_gains};
pub use wav::{Channels, save_wav, wav_bytes};

/// File extensions sound files may have.
pub const EXTENSIONS: [&str; 5] = ["wav", "ogg", "oga", "mp3", "flac"];

#[cfg(test)]
mod tests;
