//! Screen power and brightness, as the stock app handled them. The level follows the room's light
//! (sensord's reading) with the app's curve, smoothing and ramp, or stays at the level in
//! screen.json. On battery the screen goes off after 5 minutes without a touch (`idle` in
//! screen.json; `idle_charging` does the same on the charger), and plugging or unplugging the
//! charger lights it. The settings' Screen pages and the control panel write screen.json, read again
//! when it changes. A screen lit when the night begins (`night`, which is off by default) goes
//! off until it ends; a night that would begin on New Year's Eve waits for 1 am, after the
//! fireworks. A short press of the power key switches the screen; holding it for 1.5 s lights a
//! dark screen, or powers the device off. An alarm lights it by creating /run/open-cgs2/wake.
use crate::link::minutes;
use crate::link::ui::Ui;
use crate::log;
use crate::root::Root;
use serde_json::Value;
use std::io::Read;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const BACKLIGHT: &str = "/sys/class/backlight/backlight/brightness";
const POWER_KEY: &str = "/dev/input/event0";
const TOUCH: &str = "/dev/input/event1";
const SENSORS: &str = "/run/open-cgs2/sensors";
const PREFS: &str = "/userdata/open-cgs2/screen.json";
/// Marks a screen turned off at midnight, so that it comes back on when the night ends.
const NIGHT_OFF: &str = "/run/open-cgs2/night-off";
/// Created by the screen when an alarm rings: lights the screen, night or not.
const WAKE: &str = "/run/open-cgs2/wake";
/// For `new_year`: whether the fireworks play, which put the night off.
const SYSTEM: &str = "/userdata/open-cgs2/system.json";
/// Minutes after midnight when the fireworks are over for certain.
const PARTY_END: u32 = 60;
const EV_KEY: u16 = 1;
const KEY_POWER: u16 = 116;
const EVENT_SIZE: usize = std::mem::size_of::<libc::timeval>() + 8;
const LONG_PRESS: Duration = Duration::from_millis(1500);
const RAMP_TICK: Duration = Duration::from_millis(30);
const RAMP_STEP: i32 = 3;
/// How long the touch reader rests after a read: only the time of the last touch matters, and a
/// finger on the screen sends over a hundred packets a second while the screen is busy drawing.
const TOUCH_REST: Duration = Duration::from_millis(250);

/// The last touch or key press.
static ACTIVE: Mutex<Option<Instant>> = Mutex::new(None);
/// The backlight level while on, ramping towards the one for the room's light.
static LEVEL: AtomicU32 = AtomicU32::new(500);

/// What screen.json sets.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Prefs {
    /// Follow the room's light; otherwise stay at `level`.
    auto: bool,
    /// Backlight level, 20..=1000.
    level: u32,
    /// Minutes without a touch before the screen turns off on battery; None keeps it on.
    idle: Option<u64>,
    /// The same on the charger.
    idle_charging: Option<u64>,
    /// When the screen is off at night; None keeps it on.
    night: Option<Night>,
}

/// Minutes after local midnight, across midnight when `to` is the smaller.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Night {
    from: u32,
    to: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Day {
    NewYearsEve,
    NewYear,
    Other,
}

impl Night {
    fn from_json(v: &Value) -> Option<Night> {
        let at = |key: &str, default: u32| v[key].as_str().and_then(minutes).unwrap_or(default);
        let n = Night { from: at("from", 0), to: at("to", 8 * 60) };
        (v["on"] == true && n.from != n.to).then_some(n)
    }

    fn covers(&self, m: u32) -> bool {
        if self.from < self.to { (self.from..self.to).contains(&m) } else { m >= self.from || m < self.to }
    }

    /// Whether the night begins between the minutes `prev` and `now` of `day`.
    fn begins(&self, prev: u32, now: u32, day: Day) -> bool {
        let party = |at: u32| match day {
            Day::NewYearsEve => at >= 12 * 60,
            Day::NewYear => at < PARTY_END,
            Day::Other => false,
        };
        // What the party put off begins after it, if the night is not over by then.
        let late = day == Day::NewYear && (self.from < PARTY_END || self.from >= 12 * 60) && self.covers(PARTY_END);
        (passed(prev, now, self.from) && !party(self.from)) || (late && passed(prev, now, PARTY_END))
    }
}

impl Prefs {
    fn from_json(v: &Value) -> Prefs {
        Prefs {
            auto: v["auto"].as_bool().unwrap_or(true),
            level: v["level"].as_u64().map_or(500, |l| l.clamp(20, 1000) as u32),
            idle: match &v["idle"] {
                Value::Null => Some(5),
                i => i.as_u64().filter(|m| *m > 0),
            },
            idle_charging: v["idle_charging"].as_u64().filter(|m| *m > 0),
            night: Night::from_json(&v["night"]),
        }
    }

    /// When screen.json last changed, to read it again.
    fn changed() -> Option<std::time::SystemTime> {
        std::fs::metadata(PREFS).and_then(|m| m.modified()).ok()
    }

    fn load() -> Prefs {
        Prefs::from_json(&std::fs::read_to_string(PREFS).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default())
    }
}

fn brightness() -> Option<u32> {
    std::fs::read_to_string(BACKLIGHT).ok()?.trim().parse().ok()
}

/// Whether the screen is lit; as if it were, where that cannot be read.
pub fn seen() -> bool {
    lit() != Some(false)
}

fn lit() -> Option<bool> {
    brightness().map(|b| b > 0)
}

fn write_backlight(level: u32) {
    if let Err(e) = std::fs::write(BACKLIGHT, level.to_string()) {
        log(format!("backlight: {e}"));
    }
}

fn active() {
    *ACTIVE.lock().unwrap() = Some(Instant::now());
}

/// The app's backlight level (20..1000) for the averaged light in lux, piecewise linear.
fn level_for(lux: i32) -> i32 {
    const SEGMENTS: [(i32, i32, i32, i32); 4] = [(4, 21, 50, 300), (51, 301, 300, 600), (301, 601, 900, 900), (901, 901, 1500, 1000)];
    if lux <= 3 {
        return 20;
    }
    for (x1, y1, x2, y2) in SEGMENTS {
        if lux <= x2 {
            let slope = ((y1 - y2) as f64 / (x1 - x2) as f64) as f32;
            let icpt = (y1 as f64 - slope as f64 * x1 as f64) as f32;
            return slope.mul_add(lux as f32, icpt) as i32;
        }
    }
    1000
}

/// The app's light filter: the mean of the last 10 readings, skipping any that changed faster
/// than 200 lux/s since the last one kept.
#[derive(Default)]
struct LightFilter {
    kept: std::collections::VecDeque<i32>,
    at: Option<Instant>,
}

impl LightFilter {
    fn update(&mut self, lux: i32, now: Instant) -> i32 {
        let jump = match (self.kept.back(), self.at) {
            (Some(&last), Some(at)) => (lux - last).abs() as f64 / now.duration_since(at).as_secs_f64().max(1.0) > 200.0,
            _ => false,
        };
        if !jump {
            self.kept.push_back(lux);
            self.at = Some(now);
            if self.kept.len() > 10 {
                self.kept.pop_front();
            }
        }
        self.kept.iter().sum::<i32>() / self.kept.len().max(1) as i32
    }
}

fn set(on: bool, why: &str) {
    active();
    if lit() == Some(on) {
        return;
    }
    log(format!("screen {} ({why})", if on { "on" } else { "off" }));
    write_backlight(if on { LEVEL.load(Ordering::Relaxed) } else { 0 });
}

/// Powers off, as the app's power menu did: on the charger the device reboots into charging.
/// sensord saves its state on the way down.
pub fn power_off() {
    let cmd: &[&str] = if room().1 == Some(true) { &["reboot", "charge"] } else { &["poweroff"] };
    log("power off");
    if let Err(e) = std::process::Command::new(cmd[0]).args(&cmd[1..]).spawn() {
        log(format!("{}: {e}", cmd[0]));
    }
}

/// Calls `f` with each input event's type, code and value, taking all that wait in one read and
/// resting for `rest` after it (what the kernel's queue cannot hold meanwhile is dropped).
fn watch(path: &str, rest: Duration, mut f: impl FnMut(u16, u16, i32)) {
    let mut dev = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) => return log(format!("{path}: {e}")),
    };
    let mut events = [0u8; EVENT_SIZE * 256];
    loop {
        let n = match dev.read(&mut events) {
            Ok(n) if n >= EVENT_SIZE => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            _ => break,
        };
        for ev in events[..n].chunks_exact(EVENT_SIZE) {
            let at = EVENT_SIZE - 8;
            let kind = u16::from_ne_bytes([ev[at], ev[at + 1]]);
            let code = u16::from_ne_bytes([ev[at + 2], ev[at + 3]]);
            let value = i32::from_ne_bytes([ev[at + 4], ev[at + 5], ev[at + 6], ev[at + 7]]);
            f(kind, code, value);
        }
        thread::sleep(rest);
    }
    log(format!("{path}: reader stopped"));
}

/// Short presses switch the screen; a 1.5 s hold lights it, or powers off if lit.
fn watch_key() {
    let down: Arc<(Mutex<Option<Instant>>, Condvar)> = Arc::default();
    {
        let down = down.clone();
        // Asleep until a press, and then until the press has lasted LONG_PRESS or a newer one came.
        thread::spawn(move || {
            let (down, pressed) = &*down;
            let mut since = down.lock().unwrap();
            loop {
                let Some(t) = *since else {
                    since = pressed.wait(since).unwrap();
                    continue;
                };
                let left = LONG_PRESS.saturating_sub(t.elapsed());
                if !left.is_zero() {
                    since = pressed.wait_timeout(since, left).unwrap().0;
                    continue;
                }
                *since = None;
                drop(since);
                if lit() == Some(true) {
                    power_off();
                } else {
                    set(true, "power key held");
                }
                since = down.lock().unwrap();
            }
        });
    }
    watch(POWER_KEY, Duration::ZERO, |kind, code, value| {
        if kind != EV_KEY || code != KEY_POWER {
            return;
        }
        let (down, pressed) = &*down;
        match value {
            1 => {
                *down.lock().unwrap() = Some(Instant::now());
                pressed.notify_one();
            }
            0 if down.lock().unwrap().take().is_some() => {
                if let Some(l) = lit() {
                    set(!l, "power key");
                }
            }
            _ => {}
        }
    });
}

/// Minutes after local midnight, and the day as the night sees it.
fn local_time() -> Option<(u32, Day)> {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return None;
        }
        let day = match (tm.tm_mon, tm.tm_mday) {
            (11, 31) => Day::NewYearsEve,
            (0, 1) => Day::NewYear,
            _ => Day::Other,
        };
        Some((tm.tm_hour as u32 * 60 + tm.tm_min as u32, day))
    }
}

/// Whether the screen celebrates the New Year (`new_year` in system.json).
fn celebrates() -> bool {
    crate::root::read_json(SYSTEM).is_none_or(|v| v["new_year"] != false)
}

/// Switches the screen for the control panel; off a device, in the file that stands in for the
/// backlight.
pub fn switch(root: &Root, on: bool, why: &str) {
    if root.real() {
        return set(on, why);
    }
    log(format!("screen {} ({why})", if on { "on" } else { "off" }));
    let _ = std::fs::write(root.path(BACKLIGHT), if on { "500" } else { "0" });
}

/// Whether the screen is on, and its level while it is.
pub fn now(root: &Root) -> Option<(bool, u32)> {
    let level: u32 = root.text(BACKLIGHT)?.parse().ok()?;
    Some((level > 0, if level > 0 { level } else { LEVEL.load(Ordering::Relaxed) }))
}

/// Whether minute `at` lies in (prev, now], across midnight. Larger steps are clock jumps.
fn passed(prev: u32, now: u32, at: u32) -> bool {
    let step = (now + 1440 - prev) % 1440;
    let to = (at + 1440 - prev) % 1440;
    step <= 5 && to > 0 && to <= step
}

/// sensord's light reading and whether the battery is charging.
fn room() -> (Option<i32>, Option<bool>) {
    let v: Value = std::fs::read_to_string(SENSORS).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    (v["illuminance"].as_i64().map(|l| l as i32), v["charging"].as_bool())
}

pub fn run(ui: Ui) {
    thread::spawn(watch_key);
    thread::spawn(|| watch(TOUCH, TOUCH_REST, |_, _, _| active()));
    let uptime: f64 = std::fs::read_to_string("/proc/uptime").ok().and_then(|u| u.split_whitespace().next()?.parse().ok()).unwrap_or(0.0);
    if uptime < 180.0 {
        set(true, "boot");
    }
    active();
    let mut prefs = Prefs::load();
    let mut prefs_at = Prefs::changed();
    // A level set by hand is reached at once rather than at the ramp's pace.
    let mut fast = false;
    let mut prev = local_time().map(|(n, _)| n);
    let mut filter = LightFilter::default();
    let mut target: Option<i32> = None;
    let mut charging = None;
    let mut next = Instant::now();
    loop {
        // Asleep until the next second's look around, unless the backlight is on its way to a level.
        thread::sleep(if target.is_some() { RAMP_TICK } else { next.saturating_duration_since(Instant::now()) });
        if let Some(t) = target {
            let current = LEVEL.load(Ordering::Relaxed) as i32;
            let size = if fast { ((t - current).abs() / 8).max(RAMP_STEP) } else { RAMP_STEP };
            let step = if t > current { size } else { -size };
            let level = if (current + step - t).abs() < size { t } else { current + step };
            LEVEL.store(level as u32, Ordering::Relaxed);
            if level == t {
                target = None;
            }
            if lit() == Some(true) {
                write_backlight(level as u32);
            }
        }
        if Instant::now() < next {
            continue;
        }
        next += Duration::from_secs(1);
        ui.screen(seen());
        if Prefs::changed() != prefs_at {
            prefs_at = Prefs::changed();
            let new = Prefs::load();
            fast = !new.auto;
            if new != prefs {
                log(format!("screen: {new:?}"));
            }
            let moved = (new.auto, new.level) != (prefs.auto, prefs.level);
            prefs = new;
            if fast && moved && lit() != Some(true) {
                set(true, "brightness set");
            }
            // A night that no longer covers this minute is over.
            if local_time().is_some_and(|(n, _)| !prefs.night.is_some_and(|w| w.covers(n))) && std::fs::remove_file(NIGHT_OFF).is_ok() {
                set(true, "night over");
            }
        }
        if std::fs::remove_file(WAKE).is_ok() && lit() != Some(true) {
            set(true, "alarm");
        }
        let (light, plugged) = room();
        let current = LEVEL.load(Ordering::Relaxed) as i32;
        if !prefs.auto {
            target = (prefs.level as i32 != current).then_some(prefs.level as i32);
        } else if let Some(lux) = light {
            let want = level_for(filter.update(lux, Instant::now()));
            target = ((want - current).abs() >= 10).then_some(want);
            fast = false;
        }
        if plugged.is_some() && charging.is_some() && plugged != charging {
            set(true, if plugged == Some(true) { "charger plugged in" } else { "charger unplugged" });
        }
        charging = plugged.or(charging);
        let idle = ACTIVE.lock().unwrap().map_or(Duration::ZERO, |t| t.elapsed());
        let limit = match charging {
            Some(false) => prefs.idle,
            Some(true) => prefs.idle_charging,
            None => None,
        };
        if lit() == Some(true) && limit.is_some_and(|m| idle >= Duration::from_secs(m * 60)) {
            set(false, if charging == Some(true) { "idle on the charger" } else { "idle on battery" });
        }
        let now = local_time();
        if let (Some(p), Some((n, today)), Some(night)) = (prev, now, prefs.night) {
            let day = if p != n && today != Day::Other && !celebrates() { Day::Other } else { today };
            if night.begins(p, n, day) && lit() == Some(true) {
                set(false, "night");
                if let Err(e) = std::fs::write(NIGHT_OFF, "") {
                    log(format!("{NIGHT_OFF}: {e}"));
                }
            }
            if passed(p, n, night.to) && std::fs::remove_file(NIGHT_OFF).is_ok() {
                set(true, "night over");
            }
        }
        prev = now.map(|(n, _)| n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn follows_the_apps_brightness_curve() {
        assert_eq!([level_for(0), level_for(4), level_for(50), level_for(51), level_for(300), level_for(1500), level_for(5000)], [20, 21, 300, 301, 600, 1000, 1000]);
        let mut f = LightFilter::default();
        let t = Instant::now();
        assert_eq!(f.update(50, t), 50);
        assert_eq!(f.update(1000, t + Duration::from_secs(1)), 50);
        assert_eq!(f.update(60, t + Duration::from_secs(2)), 55);
    }

    #[test]
    fn reads_prefs_with_defaults() {
        assert_eq!(Prefs::from_json(&json!({})), Prefs { auto: true, level: 500, idle: Some(5), idle_charging: None, night: None });
        assert_eq!(Prefs::from_json(&json!({"night": {"on": true}})).night, Some(Night { from: 0, to: 480 }));
        assert_eq!(
            Prefs::from_json(&json!({"auto": false, "level": 5000, "idle": 0, "idle_charging": 15, "night": {"on": false}})),
            Prefs { auto: false, level: 1000, idle: None, idle_charging: Some(15), night: None }
        );
    }

    #[test]
    fn notices_the_night_beginning_and_ending() {
        let night = |from: u32, to: u32| Night { from, to };
        let n = night(0, 480);
        assert!(n.begins(1439, 0, Day::Other) && passed(479, 480, n.to));
        assert!(!n.begins(0, 1, Day::Other) && !passed(100, 400, n.to));
        assert!(n.covers(479) && !n.covers(480) && night(1380, 420).covers(0) && !night(1380, 420).covers(720));
    }

    #[test]
    fn the_night_waits_for_the_fireworks() {
        let n = Night { from: 0, to: 480 };
        assert!(!n.begins(1439, 0, Day::NewYear) && n.begins(59, 60, Day::NewYear));
        let n = Night { from: 23 * 60, to: 420 };
        assert!(!n.begins(1379, 1380, Day::NewYearsEve) && n.begins(59, 60, Day::NewYear) && n.begins(1379, 1380, Day::NewYear));
        // One that starts later, or is over by then, is not touched.
        let n = Night { from: 120, to: 480 };
        assert!(!n.begins(59, 60, Day::NewYear) && n.begins(119, 120, Day::NewYear));
        assert!(!Night { from: 1380, to: 30 }.begins(59, 60, Day::NewYear));
    }
}
