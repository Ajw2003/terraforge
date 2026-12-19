//! Writing WAV files: 16-bit, [`RATE`] samples per second.

use crate::data::{RATE, SoundData};
use std::path::Path;

/// Mono or stereo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channels {
    /// One channel: the average of left and right.
    Mono,
    Stereo,
}

/// The bytes of a 16-bit PCM WAV file holding `frames` at [`RATE`].
pub fn wav_bytes(frames: &[[f32; 2]], channels: Channels) -> Vec<u8> {
    let ch: u16 = match channels {
        Channels::Mono => 1,
        Channels::Stereo => 2,
    };
    let data_len = frames.len() as u32 * ch as u32 * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * ch as u32 * 2).to_le_bytes());
    out.extend_from_slice(&(ch * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    let q = |s: f32| ((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes();
    for f in frames {
        match channels {
            Channels::Mono => out.extend_from_slice(&q((f[0] + f[1]) * 0.5)),
            Channels::Stereo => {
                out.extend_from_slice(&q(f[0]));
                out.extend_from_slice(&q(f[1]));
            }
        }
    }
    out
}

/// Writes a WAV file. Writes `<file>.saving` first and renames it, so a
/// failed write keeps any old file whole.
pub fn save_wav(path: &Path, sound: &SoundData, channels: Channels) -> std::io::Result<()> {
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("wav.saving");
    std::fs::write(&tmp, wav_bytes(&sound.frames, channels))?;
    std::fs::rename(&tmp, path)
}
