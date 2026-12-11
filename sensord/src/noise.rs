//! Sound level from the microphone, measured as the stock sampler does: `arecord` at 22.05 kHz
//! mono, the loudest 50 ms RMS of each half second in dBFS, mapped to dB by Qingping's curve.

use crate::{log, Shared};
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const RATE: usize = 22_050;
const WINDOW: usize = RATE / 20;
const CHUNK: usize = RATE / 2;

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
            .args(["-q", "-D", "default", "-r", "22050", "-c", "1", "-f", "S16_LE", "-t", "raw"])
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
        let mut bytes = vec![0u8; CHUNK * 2];
        // The first chunk after opening the capture holds the codec's start-up click.
        let mut first = true;
        while out.read_exact(&mut bytes).is_ok() {
            let samples: Vec<i16> = bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
            if std::mem::take(&mut first) {
                continue;
            }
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
}
