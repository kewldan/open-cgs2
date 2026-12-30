//! Voice commands in Russian, recognized on the device by TinyASR.
//!
//! `voice serve` answers the screen (ui/stock/OpenCgs2/Voice.qml): it asks for a phrase in
//! /run/open-cgs2/voice/cmd, {"n": number, "op": "listen" | "cancel"}, and follows it in .../state,
//! {"n", "state": "listening" | "thinking" | "heard" | "nothing" | "failed", "text", "command"}.
//! The microphone is read only from the one to the other, and nothing leaves the device.
//! `voice hear FILE.raw…` says what recordings (the codec's four channels at 48 kHz) ask for.

mod audio;
mod commands;
mod listen;

use audio::{Microphone, BLOCK};
use listen::{Event, Session, Step};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command as Program, Stdio};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tinyasr::{Models, Vad};

/// Two of the four cores: with all of them a phrase takes 0.15 s less, and the screen stutters.
const THREADS: usize = 2;

#[derive(Debug, PartialEq)]
pub enum Command {
    Listen(u64),
    Cancel(u64),
}

type Error = Box<dyn std::error::Error>;

fn folder(name: &str, default: &str) -> PathBuf {
    std::env::var_os(name).map_or_else(|| default.into(), PathBuf::from)
}

/// The recognizer and the VAD, from VOICE_MODEL or beside the program.
fn load() -> Result<(Arc<Models>, Arc<Vad>), Error> {
    let dir = folder("VOICE_MODEL", "/opt/open-cgs2/voice-model");
    let vad = dir.join("silero_vad.onnx");
    let mut models = Models::load_file(dir.join("en-ru-uk.tzf"), &vad)?;
    models.set_threads(THREADS);
    Ok((Arc::new(models), Arc::new(Vad::from_onnx(&std::fs::read(vad)?)?)))
}

/// Reads the recording from `from` on a thread of its own, until it ends or nobody listens.
fn record(mut from: impl Read + Send + 'static, session: u64, events: Sender<Event>) {
    std::thread::spawn(move || {
        let mut microphone = Microphone::new();
        let mut block = vec![0u8; BLOCK];
        while from.read_exact(&mut block).is_ok() {
            if events.send(Event::Audio { session, chunk: microphone.block(&block) }).is_err() {
                return;
            }
        }
        let _ = events.send(Event::Ended { session });
    });
}

fn parse(text: &str) -> Option<Command> {
    let v: Value = serde_json::from_str(text).ok()?;
    let n = v["n"].as_u64()?;
    match v["op"].as_str()? {
        "listen" => Some(Command::Listen(n)),
        "cancel" => Some(Command::Cancel(n)),
        _ => None,
    }
}

/// Sends each new command. The kernel says when the file is written, so waiting costs nothing.
fn watch(dir: &Path, events: Sender<Event>) -> Result<(), Error> {
    let file = dir.join("cmd");
    let wait = changes(dir)?;
    std::thread::spawn(move || {
        let mut last = String::new();
        loop {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            if text != last {
                if let Some(c) = parse(&text) {
                    if events.send(Event::Command(c)).is_err() {
                        return;
                    }
                }
                last = text;
            }
            wait();
        }
    });
    Ok(())
}

#[cfg(target_os = "linux")]
fn changes(dir: &Path) -> Result<impl Fn() + Send, Error> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(dir.as_os_str().as_bytes())?;
    let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
    if fd < 0 || unsafe { libc::inotify_add_watch(fd, path.as_ptr(), libc::IN_CLOSE_WRITE) } < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(move || {
        let mut events = [0u8; 4096];
        if unsafe { libc::read(fd, events.as_mut_ptr().cast(), events.len()) } <= 0 {
            std::thread::sleep(Duration::from_secs(1));
        }
    })
}

#[cfg(not(target_os = "linux"))]
fn changes(_: &Path) -> Result<impl Fn() + Send, Error> {
    Ok(|| std::thread::sleep(Duration::from_millis(50)))
}

fn write(dir: &Path, v: Value) {
    let tmp = dir.join("state.tmp");
    if let Err(e) = std::fs::write(&tmp, v.to_string()).and_then(|_| std::fs::rename(tmp, dir.join("state"))) {
        eprintln!("voice: state: {e}");
    }
}

/// `arecord`, stopped and waited for when it goes.
struct Recorder(Child);
impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn recorder() -> std::io::Result<(Recorder, std::process::ChildStdout)> {
    let program = std::env::var("VOICE_ARECORD").unwrap_or_else(|_| "arecord".into());
    let mut child = Program::new(program)
        .args(["-q", "-D", "dsnooper", "-r", "48000", "-c", "4", "-f", "S16_LE", "-t", "raw"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let out = child.stdout.take().expect("piped");
    Ok((Recorder(child), out))
}

fn serve() -> Result<(), Error> {
    // If memory runs out, the kernel takes this process and not sensord or the screen.
    let _ = std::fs::write("/proc/self/oom_score_adj", "1000");
    let dir = folder("VOICE_RUN", "/run/open-cgs2/voice");
    std::fs::create_dir_all(&dir)?;
    // One asked for before this start is not answered.
    let _ = std::fs::remove_file(dir.join("cmd"));
    let (models, vad) = load()?;
    let (events, inbox) = channel();
    watch(&dir, events.clone())?;
    write(&dir, json!({ "state": "ready" }));

    let mut now: Option<(Session, Recorder)> = None;
    let mut shown = Step::Listen;
    // A microphone that gives nothing would leave the screen listening for ever.
    let mut since = Instant::now();
    loop {
        let event = match inbox.recv_timeout(Duration::from_secs(if now.is_some() { 2 } else { 3600 })) {
            Ok(e) => Some(e),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(e) => return Err(e.into()),
        };
        if let Some(Event::Command(command)) = event {
            // The one before is over either way: its microphone goes, and what it still hears is
            // not of this session.
            now = None;
            if let Command::Listen(n) = command {
                match recorder() {
                    Ok((child, out)) => {
                        record(out, n, events.clone());
                        now = Some((Session::new(n, models.clone(), vad.clone(), events.clone()), child));
                        shown = Step::Nothing;
                        since = Instant::now();
                    }
                    Err(e) => {
                        eprintln!("voice: arecord: {e}");
                        write(&dir, json!({ "n": n, "state": "failed" }));
                    }
                }
            }
            continue;
        }
        let Some((session, _)) = now.as_mut() else { continue };
        let id = session.id;
        let step = match event {
            Some(Event::Audio { session: s, chunk }) if s == id => session.audio(&chunk),
            Some(Event::Heard { session: s, take, text }) if s == id => session.heard(take, text),
            // From the start: no microphone, not a silent room.
            Some(Event::Ended { session: s }) if s == id && shown != Step::Nothing => session.ended(),
            Some(Event::Ended { session: s }) if s != id => continue,
            Some(Event::Ended { .. }) | None => {
                eprintln!("voice: no sound from the microphone");
                write(&dir, json!({ "n": id, "state": "failed" }));
                now = None;
                continue;
            }
            Some(_) => continue,
        };
        if step == shown {
            continue;
        }
        match &step {
            Step::Listen => write(&dir, json!({ "n": id, "state": "listening" })),
            Step::Think => write(&dir, json!({ "n": id, "state": "thinking" })),
            Step::Nothing => {
                write(&dir, json!({ "n": id, "state": "nothing" }));
                now = None;
            }
            Step::Heard(text) => {
                write(&dir, json!({ "n": id, "state": "heard", "text": text, "command": commands::command(text) }));
                eprintln!("voice: a phrase took {:.1} s", since.elapsed().as_secs_f32());
                now = None;
            }
        }
        shown = step;
    }
}

/// Runs recordings through all that a phrase goes through, as fast as they are read.
fn hear(files: &[String]) -> Result<(), Error> {
    let (models, vad) = load()?;
    for (i, file) in files.iter().enumerate() {
        let (events, inbox) = channel();
        record(std::fs::File::open(file)?, i as u64, events.clone());
        let mut session = Session::new(i as u64, models.clone(), vad.clone(), events);
        let began = Instant::now();
        let text = loop {
            let step = match inbox.recv()? {
                Event::Audio { chunk, .. } => session.audio(&chunk),
                Event::Heard { take, text, .. } => session.heard(take, text),
                Event::Ended { .. } => session.ended(),
                Event::Command(_) => continue,
            };
            match step {
                Step::Heard(text) => break Some(text),
                Step::Nothing => break None,
                _ => {}
            }
        };
        let command = text.as_deref().and_then(commands::command);
        println!("{}", json!({ "file": file, "text": text, "command": command, "seconds": (began.elapsed().as_secs_f64() * 100.0).round() / 100.0 }));
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.split_first().map(|(c, rest)| (c.as_str(), rest)) {
        Some(("serve", [])) => serve(),
        Some(("hear", files)) if !files.is_empty() => hear(files),
        _ => Err("usage: voice serve | hear FILE.raw…".into()),
    };
    if let Err(e) = result {
        eprintln!("voice: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_from_the_screen() {
        assert_eq!(parse(r#"{"n":12,"op":"listen"}"#), Some(Command::Listen(12)));
        assert_eq!(parse(r#"{"n":13,"op":"cancel"}"#), Some(Command::Cancel(13)));
        for bad in ["", "{", r#"{"op":"listen"}"#, r#"{"n":1,"op":"shout"}"#] {
            assert_eq!(parse(bad), None);
        }
    }
}
