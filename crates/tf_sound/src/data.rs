//! A decoded sound, and reading sound files into one.

use std::io::Cursor;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

/// Samples per second for every sound TerraForge mixes.
pub const RATE: u32 = 48_000;

/// A whole sound in memory: stereo frames at [`RATE`], each sample -1 to 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundData {
    pub frames: Vec<[f32; 2]>,
}

impl SoundData {
    pub fn new(frames: Vec<[f32; 2]>) -> Self {
        Self { frames }
    }

    /// The same samples in both ears.
    pub fn from_mono(samples: &[f32]) -> Self {
        Self {
            frames: samples.iter().map(|&s| [s, s]).collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Length in seconds.
    pub fn seconds(&self) -> f32 {
        self.frames.len() as f32 / RATE as f32
    }

    /// The loudest sample, 0 to 1 (or more if it clips).
    pub fn peak(&self) -> f32 {
        self.frames
            .iter()
            .flat_map(|f| f.iter())
            .fold(0.0f32, |m, s| m.max(s.abs()))
    }

    /// Loudness outline for drawing: the loudest sample in each of `columns`
    /// equal slices, 0 to 1.
    pub fn outline(&self, columns: usize) -> Vec<f32> {
        if columns == 0 || self.frames.is_empty() {
            return vec![0.0; columns];
        }
        let n = self.frames.len();
        (0..columns)
            .map(|c| {
                let a = c * n / columns;
                let b = ((c + 1) * n / columns).max(a + 1).min(n);
                self.frames[a..b]
                    .iter()
                    .fold(0.0f32, |m, f| m.max(f[0].abs()).max(f[1].abs()))
                    .min(1.0)
            })
            .collect()
    }
}

/// Reads a sound file (WAV, OGG Vorbis, MP3 or FLAC) from its bytes.
/// `extension` ("wav", "ogg"...) helps pick the reader; it may be None.
/// The result is stereo at [`RATE`]: mono files play in both ears, files
/// with more than two channels keep the first two.
pub fn decode(bytes: &[u8], extension: Option<&str>) -> Result<SoundData, String> {
    let mss = MediaSourceStream::new(Box::new(Cursor::new(bytes.to_vec())), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = extension {
        hint.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| {
            "this is not a sound file TerraForge can read (WAV, OGG, MP3 or FLAC)".to_string()
        })?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| "the file has no sound in it".to_string())?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or_else(|| "the file's sound is in a form TerraForge can't read".to_string())?
        .clone();
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&params, &AudioDecoderOptions::default())
        .map_err(|_| "the file's sound is in a form TerraForge can't read".to_string())?;

    let mut rate = 0u32;
    let mut frames: Vec<[f32; 2]> = Vec::new();
    let mut buf: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(Error::IoError(_)) => break,
            Err(_) => break,
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(audio) => {
                rate = audio.spec().rate();
                let channels = audio.spec().channels().count().max(1);
                buf.resize(audio.samples_interleaved(), 0.0);
                audio.copy_to_slice_interleaved(&mut buf);
                for f in buf.chunks(channels) {
                    let l = f[0];
                    let r = if channels > 1 { f[1] } else { f[0] };
                    frames.push([l, r]);
                }
            }
            Err(Error::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }
    if frames.is_empty() || rate == 0 {
        return Err("the file has no sound in it".into());
    }
    Ok(SoundData::new(resample(&frames, rate)))
}

/// Changes a sound's rate to [`RATE`], reading between samples on a
/// straight line (linear), which keeps the sound smooth for these rates.
pub fn resample(frames: &[[f32; 2]], from_rate: u32) -> Vec<[f32; 2]> {
    if from_rate == RATE || frames.is_empty() || from_rate == 0 {
        return frames.to_vec();
    }
    let ratio = from_rate as f64 / RATE as f64;
    let out_len = ((frames.len() as f64) / ratio).round().max(1.0) as usize;
    (0..out_len)
        .map(|i| {
            let x = i as f64 * ratio;
            let a = (x.floor() as usize).min(frames.len() - 1);
            let b = (a + 1).min(frames.len() - 1);
            let t = (x - a as f64) as f32;
            [
                frames[a][0] + (frames[b][0] - frames[a][0]) * t,
                frames[a][1] + (frames[b][1] - frames[a][1]) * t,
            ]
        })
        .collect()
}
