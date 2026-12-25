//! The screen's power and brightness on the CGS2, and the web requests the screen cannot make
//! itself, Wi-Fi for the screen's Wi-Fi pages, the alarms' page for a phone, and the connection to
//! the control panel; the screen is QML that qmlscene draws.
//!
//! `panel link ROOT` runs only that connection, on the files under ROOT, to try it off a device
//! (scripts/sim-device.py).
mod fetch;
mod link;
mod relay;
mod root;
mod screen;
mod web_alarms;
mod wifi;

use std::time::{SystemTime, UNIX_EPOCH};

pub fn log(msg: impl std::fmt::Display) {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) % 86400;
    eprintln!("{:02}:{:02}:{:02} {msg}", t / 3600, t / 60 % 60, t % 60);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [link, dir] = &args[..] {
        if link == "link" && dir.len() > 1 {
            let root = root::Root::new(dir);
            return link::run(root.clone(), link::ui::Ui::new(&root));
        }
    }
    fetch::run();
    wifi::run();
    web_alarms::run();
    let root = root::Root::new("/");
    let ui = link::ui::Ui::new(&root);
    let screen = ui.clone();
    std::thread::spawn(move || link::run(root, ui));
    screen::run(screen);
}
