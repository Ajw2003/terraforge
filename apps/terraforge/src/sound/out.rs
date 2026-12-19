//! Sending the mixer to the sound card, with cpal.
//!
//! The mixer lives behind a lock shared with the sound card's thread. The
//! editor changes voices once a frame; the sound card asks for samples
//! whenever it needs them. When the card wants another rate than
//! `tf_sound::RATE`, samples are read between on a straight line.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};
use tf_sound::{Mixer, RATE};

/// An open sound card stream. Sound stops when this is dropped.
pub struct SoundOut {
    _stream: cpal::Stream,
}

/// Turns the mixer's 48 kHz frames into the card's rate.
struct Feed {
    mixer: Arc<Mutex<Mixer>>,
    buf: Vec<[f32; 2]>,
    /// Where in `buf` the next output frame reads, in mixer frames.
    pos: f64,
    step: f64,
}

impl Feed {
    fn next(&mut self) -> [f32; 2] {
        while self.pos + 1.0 >= self.buf.len() as f64 {
            // Keep the last frame so reading between frames stays smooth.
            let keep = self.buf.last().copied();
            let drop = self.buf.len().saturating_sub(1);
            self.buf.drain(..drop);
            self.pos -= drop as f64;
            let start = self.buf.len();
            self.buf.resize(start + 256, [0.0; 2]);
            match self.mixer.lock() {
                Ok(mut m) => m.mix(&mut self.buf[start..]),
                Err(_) => self.buf[start..].fill([0.0; 2]),
            }
            if keep.is_none() {
                self.pos = 0.0;
            }
        }
        let i = self.pos.floor() as usize;
        let t = (self.pos - i as f64) as f32;
        let (a, b) = (self.buf[i], self.buf[i + 1]);
        self.pos += self.step;
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }
}

fn run<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels.max(1) as usize;
    let mut feed = Feed {
        mixer,
        buf: Vec::new(),
        pos: 0.0,
        step: RATE as f64 / config.sample_rate.max(1) as f64,
    };
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                for frame in data.chunks_mut(channels) {
                    let s = feed.next();
                    for (c, v) in frame.iter_mut().enumerate() {
                        let x = match c {
                            0 => s[0],
                            1 => s[1],
                            _ => 0.0,
                        };
                        // Mono cards get both ears mixed.
                        let x = if channels == 1 {
                            (s[0] + s[1]) * 0.5
                        } else {
                            x
                        };
                        *v = T::from_sample(x);
                    }
                }
            },
            |_| {},
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

impl SoundOut {
    /// Opens the computer's default sound output. Err says why, in plain
    /// words, when there is none.
    pub fn open(mixer: Arc<Mutex<Mixer>>) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| "no speakers or headphones were found".to_string())?;
        // 48 kHz when the card takes it, so nothing needs changing.
        let supported = device
            .supported_output_configs()
            .ok()
            .and_then(|mut list| {
                list.find(|c| {
                    c.channels() >= 1
                        && c.min_sample_rate() <= RATE
                        && c.max_sample_rate() >= RATE
                        && c.sample_format() == SampleFormat::F32
                })
            })
            .map(|c| c.with_sample_rate(RATE));
        let supported = match supported {
            Some(s) => s,
            None => device
                .default_output_config()
                .map_err(|_| "the sound output could not be opened".to_string())?,
        };
        let format = supported.sample_format();
        let config: StreamConfig = supported.config();
        let stream = match format {
            SampleFormat::F32 => run::<f32>(&device, config, mixer),
            SampleFormat::I16 => run::<i16>(&device, config, mixer),
            SampleFormat::U16 => run::<u16>(&device, config, mixer),
            SampleFormat::I32 => run::<i32>(&device, config, mixer),
            SampleFormat::F64 => run::<f64>(&device, config, mixer),
            _ => Err("the sound output uses a kind of sample TerraForge can't send".into()),
        }?;
        Ok(Self { _stream: stream })
    }
}
