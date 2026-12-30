//! One phrase from the microphone: when it starts, when it has ended, and what was said.
//!
//! The recognizer takes about a second, so it starts at the first short pause while the microphone
//! still runs: if the speaker goes on, that answer is dropped and it hears the whole phrase again.

use crate::audio::{level, CHUNK, RATE};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use tinyasr::{Models, Vad, VadState};

const fn chunks(ms: usize) -> usize {
    ms * RATE / 1000 / CHUNK
}
/// Speech this long is no click or knock.
const SPOKEN: usize = chunks(130);
/// The pause to start recognizing at, and the one that ends the phrase.
const PAUSE: usize = chunks(260);
const END: usize = chunks(700);
/// How long to wait for a voice, and the longest phrase.
const WAIT: usize = chunks(5_000);
const LONGEST: usize = chunks(9_000);
/// Kept before the first sound and after the last.
const MARGIN: usize = chunks(200);
/// Silence the model hears after the phrase.
const TAIL: usize = RATE * 160 / 1000;

pub enum Event {
    Audio { session: u64, chunk: Vec<f32> },
    /// The recording has stopped by itself.
    Ended { session: u64 },
    Heard { session: u64, take: u32, text: String },
    Command(crate::Command),
    /// `say` has written what it was asked for.
    Said { file: std::path::PathBuf, seconds: f64 },
}

#[derive(Debug, PartialEq)]
pub enum Step {
    Listen,
    /// The phrase is over, the recognizer is still at it.
    Think,
    Heard(String),
    /// Nobody spoke.
    Nothing,
}

pub struct Session {
    pub id: u64,
    models: Arc<Models>,
    vad: Arc<Vad>,
    events: Sender<Event>,
    state: VadState,
    audio: Vec<f32>,
    inside: bool,
    /// Chunks of speech so far; the first and the one after the last.
    spoken: usize,
    span: Option<(usize, usize)>,
    count: usize,
    /// The recognizer is at work; `take` is the audio it was given, and only the last counts.
    busy: bool,
    take: u32,
    text: Option<String>,
}

impl Session {
    pub fn new(id: u64, models: Arc<Models>, vad: Arc<Vad>, events: Sender<Event>) -> Self {
        Session { id, models, vad, events, state: VadState::new(), audio: Vec::new(), inside: false, spoken: 0, span: None, count: 0, busy: false, take: 0, text: None }
    }

    pub fn audio(&mut self, chunk: &[f32]) -> Step {
        if self.count >= LONGEST {
            return self.step();
        }
        let p = self.vad.chunk(&mut self.state, chunk);
        self.audio.extend_from_slice(chunk);
        self.inside = p > 0.5 || (self.inside && p > 0.35);
        if self.inside {
            self.spoken += 1;
            let first = self.span.map_or(self.count, |s| s.0);
            self.span = Some((first, self.count + 1));
            // More was said than the recognizer has heard.
            self.take += (self.busy || self.text.is_some()) as u32;
            self.text = None;
        }
        self.count += 1;
        self.step()
    }

    /// The recording has stopped: what there is is all there will be.
    pub fn ended(&mut self) -> Step {
        self.count = LONGEST;
        self.step()
    }

    pub fn heard(&mut self, take: u32, text: String) -> Step {
        self.busy = false;
        if take == self.take {
            self.text = Some(text);
        }
        self.step()
    }

    fn step(&mut self) -> Step {
        let full = self.count >= LONGEST;
        let Some((first, last)) = self.span.filter(|_| self.spoken >= SPOKEN) else {
            // A knock and then nothing is nothing too.
            return if full || self.count >= WAIT && !self.inside { Step::Nothing } else { Step::Listen };
        };
        let quiet = if full { END } else { self.count - last };
        if quiet >= PAUSE && !self.busy && self.text.is_none() {
            self.recognize(first, last);
        }
        match &self.text {
            Some(text) if quiet >= END => Step::Heard(text.clone()),
            None if quiet >= END => Step::Think,
            _ => Step::Listen,
        }
    }

    fn recognize(&mut self, first: usize, last: usize) {
        self.busy = true;
        let mut x = self.audio[first.saturating_sub(MARGIN) * CHUNK..((last + MARGIN) * CHUNK).min(self.audio.len())].to_vec();
        let (session, take, models, events) = (self.id, self.take, self.models.clone(), self.events.clone());
        std::thread::spawn(move || {
            level(&mut x);
            let text = models.phrase(&x, "ru", 1, TAIL).unwrap_or_default();
            let _ = events.send(Event::Heard { session, take, text });
        });
    }
}
