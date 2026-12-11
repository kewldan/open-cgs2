//! Sound level from the microphone, measured as the stock sampler does: the loudest 50 ms RMS of
//! each half second in dBFS, mapped to dB by Qingping's curve.
//!
//! The stock sampler records ALSA's `default` at 22.05 kHz mono, which resamples the codec's
//! 48 kHz and costs 13% of a core for as long as it runs. This reads the codec's own four channels
//! at 48 kHz (`dsnooper` in the firmware's asound.conf, under 2% of a core) and takes the main
//! microphone from them as `default` does: the third channel, 16 times louder. Side by side over
//! the same 10 seconds the two agreed within 1 dB.

use crate::{log, Shared};
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const RATE: usize = 48_000;
const WINDOW: usize = RATE / 20;
const CHUNK: usize = RATE / 2;
const CHANNELS: usize = 4;
const MAIN_MIC: usize = 2;
const GAIN: i16 = 16;

/// The main microphone's samples from interleaved S16_LE frames.
fn main_mic(frames: &[u8]) -> Vec<i16> {
    frames
        .chunks_exact(CHANNELS * 2)
        .map(|f| i16::from_le_bytes([f[MAIN_MIC * 2], f[MAIN_MIC * 2 + 1]]).saturating_mul(GAIN))
        .collect()
}

/// The loudest windowed RMS of `samples`, in dB below full scale.
pub fn rms_peak_dbfs(samples: &[i16]) -> Option<f64> {
    samples
        .chunks(WINDOW)
        .filter(|w| w.len() == WINDOW)
        .map(|w| (w.iter().map(|&s| (s as f64 / 32768.0).powi(2)).sum::<f64>() / w.len() as f64).sqrt())
        .fold(None, |max: Option<f64>, r| Some(max.map_or(r, |m| m.max(r))))
        .map(|r| 20.0 * r.max(1e-9).log10())
}

/// Qingping's calibration from the stock `analyze_noise.sh`.
pub fn calibrated(dbfs: f64) -> i32 {
    let x = dbfs;
    (0.0008359 * x * x * x + 0.06354 * x * x + 2.381 * x + 103.2).round() as i32
}

pub fn run(shared: Arc<Shared>) {
    let mut failures = 0u32;
    loop {
        let child = Command::new("arecord")
            .args(["-q", "-D", "dsnooper", "-r", "48000", "-c", "4", "-f", "S16_LE", "-t", "raw"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                log(format!("noise: arecord: {e}"));
                return;
            }
        };
        let mut out = child.stdout.take().expect("piped");
        let mut bytes = vec![0u8; CHUNK * CHANNELS * 2];
        // The first chunk after opening the capture holds the codec's start-up click.
        let mut first = true;
        while out.read_exact(&mut bytes).is_ok() {
            if std::mem::take(&mut first) {
                continue;
            }
            let samples = main_mic(&bytes);
            failures = 0;
            if let Some(db) = rms_peak_dbfs(&samples) {
                shared.readings.lock().unwrap().noise = Some(calibrated(db).max(0));
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        shared.readings.lock().unwrap().noise = None;
        failures += 1;
        if failures == 1 || failures % 60 == 0 {
            log(format!("noise: capture ended ({failures} in a row)"));
        }
        thread::sleep(Duration::from_secs(failures.min(30) as u64));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_room_and_full_scale() {
        // The stock sampler's own sample: -61.19 dBFS read 4 dB on the screen.
        assert_eq!(calibrated(-61.19), 4);
        assert_eq!(calibrated(-48.0), 43);
        let loud: Vec<i16> = (0..CHUNK).map(|i| if i % 2 == 0 { i16::MAX } else { -i16::MAX }).collect();
        assert!(rms_peak_dbfs(&loud).unwrap().abs() < 0.01);
        let silent = vec![0i16; CHUNK];
        assert!(rms_peak_dbfs(&silent).unwrap() < -150.0);
    }

    #[test]
    fn takes_the_third_channel_sixteen_times_louder() {
        let frames: Vec<u8> = [[1i16, 2, 3, 4], [5, 6, -7, 8], [0, 0, 3000, 0]].iter().flatten().flat_map(|s| s.to_le_bytes()).collect();
        assert_eq!(main_mic(&frames), [48, -112, i16::MAX]);
    }
}
