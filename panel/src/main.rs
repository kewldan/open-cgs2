//! The screen's power and brightness on the CGS2; the screen itself is QML that qmlscene draws.
mod screen;

use std::time::{SystemTime, UNIX_EPOCH};

pub fn log(msg: impl std::fmt::Display) {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) % 86400;
    eprintln!("{:02}:{:02}:{:02} {msg}", t / 3600, t / 60 % 60, t % 60);
}

fn main() {
    screen::run();
}
