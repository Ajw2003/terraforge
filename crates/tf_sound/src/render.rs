//! Mixing a stretch of time offline, sample-exact, for movies and exports.

use crate::data::{RATE, SoundData};
use crate::mixer::Mixer;

/// Frames mixed between calls to the step function (10 ms).
pub const BLOCK: usize = (RATE / 100) as usize;

/// Mixes `seconds` of sound. Before each 10 ms block, `step` is called with
/// the block's time (seconds from the start) and the mixer, so the caller
/// can move the listener, start Timeline sounds and set weather volumes.
/// The same inputs always give the same samples.
pub fn render(mut mixer: Mixer, seconds: f32, mut step: impl FnMut(f32, &mut Mixer)) -> SoundData {
    let total = (seconds.max(0.0) as f64 * RATE as f64).round() as usize;
    let mut frames = vec![[0.0f32; 2]; total];
    let mut at = 0;
    while at < total {
        let end = (at + BLOCK).min(total);
        step(at as f32 / RATE as f32, &mut mixer);
        mixer.mix(&mut frames[at..end]);
        at = end;
    }
    SoundData::new(frames)
}
