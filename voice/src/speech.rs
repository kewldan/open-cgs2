//! Answers aloud: `say` (voice/say) turns a line into a WAV, and the screen plays it, as only the
//! screen can stop it for an alarm: the codec takes one player at a time.
//!
//! `say` is started when a phrase is listened to, to be ready by its answer, and leaves its 22 MB
//! once nothing has been said for REST.

use crate::{folder, Event};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

pub const REST: Duration = Duration::from_secs(60);
const VOICE: &str = "Elena";

struct Say(Child, ChildStdin);
impl Drop for Say {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub struct Speech {
    /// `say` and its data, from VOICE_SPEECH or beside the program.
    from: PathBuf,
    /// Where the WAVs go.
    dir: PathBuf,
    events: Sender<Event>,
    say: Option<Say>,
    used: Instant,
    /// The one the screen waits for, and its file.
    wanted: Option<(u64, PathBuf)>,
}

impl Speech {
    pub fn new(dir: &Path, events: Sender<Event>) -> Self {
        let from = folder("VOICE_SPEECH", "/opt/open-cgs2/speech");
        Speech { from, dir: dir.into(), events, say: None, used: Instant::now(), wanted: None }
    }

    pub fn loaded(&self) -> bool {
        self.say.is_some()
    }

    /// Loads the voice, if there is one.
    pub fn warm(&mut self) {
        self.used = Instant::now();
        let program = self.from.join("say");
        if self.say.is_some() || !program.exists() {
            return;
        }
        let child = Command::new(program).arg(self.from.join("data")).arg(VOICE).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => return eprintln!("voice: say: {e}"),
        };
        let (into, out) = (child.stdin.take().expect("piped"), child.stdout.take().expect("piped"));
        self.say = Some(Say(child, into));
        let events = self.events.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let Some((file, seconds)) = line.split_once('\t') else { continue };
                if events.send(Event::Said { file: file.into(), seconds: seconds.parse().unwrap_or(0.0) }).is_err() {
                    return;
                }
            }
        });
    }

    pub fn say(&mut self, n: u64, text: &str) {
        self.clean();
        let file = self.dir.join(format!("said-{n}.wav"));
        let line = format!("{}\t{}\n", file.display(), text.replace(char::is_control, " "));
        self.wanted = Some((n, file));
        // Again if the kernel has taken it for its memory since.
        for _ in 0..2 {
            self.warm();
            let Some(Say(_, into)) = self.say.as_mut() else { return };
            if into.write_all(line.as_bytes()).is_ok() {
                return;
            }
            self.say = None;
        }
    }

    /// The number of what `file` says, if the screen still waits for it.
    pub fn said(&mut self, file: &Path) -> Option<u64> {
        self.used = Instant::now();
        self.wanted.take_if(|w| w.1 == file).map(|w| w.0)
    }

    pub fn hush(&mut self) {
        self.wanted = None;
    }

    pub fn rest(&mut self) {
        if self.used.elapsed() >= REST {
            self.say = None;
        }
    }

    /// Those said before: the screen has read what it plays.
    fn clean(&self) {
        for f in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            if f.file_name().to_string_lossy().starts_with("said-") {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::mpsc::channel;

    /// With a `say` that writes what it was given to the file.
    fn speech(name: &str, script: &str) -> (Speech, std::sync::mpsc::Receiver<Event>) {
        let dir = std::env::temp_dir().join(format!("voice-speech-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("say"), format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(dir.join("say"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let (events, inbox) = channel();
        (Speech { from: dir.clone(), ..Speech::new(&dir, events) }, inbox)
    }
    fn next(inbox: &std::sync::mpsc::Receiver<Event>) -> (PathBuf, f64) {
        match inbox.recv_timeout(Duration::from_secs(10)).unwrap() {
            Event::Said { file, seconds } => (file, seconds),
            _ => panic!("not said"),
        }
    }

    #[test]
    fn says_the_last_one_asked_for() {
        let (mut s, inbox) = speech("last", r#"while IFS="	" read -r f t; do printf %s "$t" > "$f"; printf '%s\t1.5\n' "$f"; done"#);
        s.say(7, "Раз\nи\tдва");
        let (first, seconds) = next(&inbox);
        assert_eq!((std::fs::read_to_string(&first).unwrap().as_str(), seconds), ("Раз и два", 1.5));
        assert_eq!(s.said(&first), Some(7));
        assert_eq!(s.said(&first), None);
        s.say(8, "три");
        assert!(!first.exists());
        let second = next(&inbox).0;
        s.hush();
        assert_eq!(s.said(&second), None);
        s.rest();
        assert!(s.loaded());
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn starts_again_after_say_is_gone() {
        let (mut s, inbox) = speech("gone", r#"IFS="	" read -r f t; printf '%s\t1\n' "$f""#);
        s.say(1, "раз");
        next(&inbox);
        s.say.as_mut().unwrap().0.wait().unwrap();
        s.say(2, "два");
        assert_eq!(next(&inbox).0, s.dir.join("said-2.wav"));
        std::fs::remove_dir_all(&s.dir).unwrap();
        // And without one it is silent.
        s.say = None;
        s.say(3, "три");
        assert!(!s.loaded());
    }
}
