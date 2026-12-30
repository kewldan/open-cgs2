//! The microphone as the recognizer takes it: 16 kHz mono from the codec's four channels at 48 kHz.

pub const RATE: usize = 16_000;
/// Samples the VAD takes at a time: 32 ms.
pub const CHUNK: usize = 512;
const STEP: usize = 3;
const CHANNELS: usize = 4;
/// As in sensord's noise.rs: the main microphone is the third channel, taken 16 times louder.
const MAIN_MIC: usize = 2;
const GAIN: f32 = 16.0;
const FRAME: usize = CHANNELS * 2;
/// Bytes of the recording that make a CHUNK.
pub const BLOCK: usize = CHUNK * STEP * FRAME;
const TAPS: usize = 65;

/// Takes every third sample after a low-pass at 7.5 kHz (a windowed sinc), block by block.
pub struct Microphone {
    taps: Vec<f32>,
    /// The last samples of the block before.
    past: Vec<f32>,
}

impl Microphone {
    pub fn new() -> Self {
        let half = (TAPS / 2) as f32;
        let cutoff = 7_500.0 / 48_000.0;
        let mut taps: Vec<f32> = (0..TAPS)
            .map(|i| {
                let n = i as f32 - half;
                let t = std::f32::consts::PI * n;
                let sinc = if n == 0.0 { 2.0 * cutoff } else { (2.0 * cutoff * t).sin() / t };
                sinc * (0.54 + 0.46 * (t / half).cos())
            })
            .collect();
        let sum: f32 = taps.iter().sum();
        taps.iter_mut().for_each(|t| *t /= sum);
        Microphone { taps, past: vec![0.0; TAPS - 1] }
    }

    /// A CHUNK from each BLOCK.
    pub fn block(&mut self, bytes: &[u8]) -> Vec<f32> {
        let mut x = std::mem::take(&mut self.past);
        x.extend(bytes.chunks_exact(FRAME).map(|f| {
            i16::from_le_bytes([f[MAIN_MIC * 2], f[MAIN_MIC * 2 + 1]]) as f32 * GAIN / 32768.0
        }));
        let y = x.windows(TAPS).step_by(STEP).map(|w| w.iter().zip(&self.taps).map(|(a, b)| a * b).sum()).collect();
        self.past = x.split_off(x.len() - (TAPS - 1));
        y
    }
}

/// Without the offset, and with the peak at a half: a voice across the room is quiet.
pub fn level(x: &mut [f32]) {
    let mean = x.iter().sum::<f32>() / x.len().max(1) as f32;
    x.iter_mut().for_each(|v| *v -= mean);
    let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    if peak > 0.0 {
        x.iter_mut().for_each(|v| *v *= 0.5 / peak);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32) -> f32 {
        let bytes: Vec<u8> = (0..BLOCK / FRAME * 20)
            .flat_map(|i| [0, 0, ((i as f32 * hz * std::f32::consts::TAU / 48_000.0).sin() * 1_000.0) as i16, 0])
            .flat_map(i16::to_le_bytes)
            .collect();
        let mut mic = Microphone::new();
        let y: Vec<f32> = bytes.chunks(BLOCK).flat_map(|b| {
            let y = mic.block(b);
            assert_eq!(y.len(), CHUNK);
            y
        }).collect();
        let y = &y[CHUNK..];
        (y.iter().map(|v| v * v).sum::<f32>() / y.len() as f32).sqrt()
    }

    #[test]
    fn keeps_speech_and_drops_what_would_alias() {
        // A sine of 1000 taken 16 times louder: its RMS is 16000 / 32768 / √2.
        assert!((tone(1_000.0) - 0.345).abs() < 0.01);
        assert!(tone(10_000.0) < 0.002);
    }

    #[test]
    fn brings_a_quiet_voice_up() {
        let mut x = vec![0.11, 0.09, 0.1, 0.1];
        level(&mut x);
        assert!((x[0] - 0.5).abs() < 1e-3 && (x[1] + 0.5).abs() < 1e-3 && x[2].abs() < 1e-3);
        level(&mut []);
    }
}
