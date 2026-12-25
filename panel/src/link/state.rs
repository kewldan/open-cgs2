//! What the device tells of itself (docs/panel.md, State keys), and how often.
use crate::root::{read_json, Root};
use crate::{screen, web_alarms};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Key, seconds between looks while the dashboard is open and while it is not, and whether an
/// unchanged value is sent again.
const KEYS: [(&str, u64, u64, bool); 7] = [
    ("sensors", 2, 30, true),
    ("screen", 1, 30, false),
    ("wifi", 1, 30, false),
    ("plug", 1, 30, false),
    ("update", 1, 5, false),
    ("system", 10, 60, false),
    ("ringtones", 60, 300, false),
];

#[derive(Default)]
pub struct Telemetry {
    sent: HashMap<&'static str, (Instant, Value)>,
}

impl Telemetry {
    /// The keys due now that have something to say.
    pub fn due(&mut self, root: &Root, watched: bool) -> Option<Map<String, Value>> {
        let mut out = Map::new();
        for (key, fast, slow, always) in KEYS {
            let every = Duration::from_secs(if watched { fast } else { slow });
            // The rounds come a second apart, more or less.
            if self.sent.get(key).is_some_and(|(at, _)| at.elapsed() + Duration::from_millis(300) < every) {
                continue;
            }
            // A file being replaced or not there yet: nothing to say, but for an update that never was.
            let Some(v) = value(root, key) else { continue };
            let new = always || self.sent.get(key).is_none_or(|(_, old)| *old != v);
            if new {
                out.insert(key.into(), v.clone());
            }
            self.sent.insert(key, (Instant::now(), v));
        }
        (!out.is_empty()).then_some(out)
    }
}

fn value(root: &Root, key: &str) -> Option<Value> {
    match key {
        "sensors" => read_json(&root.run("sensors")),
        "screen" => {
            let (on, level) = screen::now(root)?;
            Some(json!({"on": on, "level": level}))
        }
        "wifi" => read_json(&root.run("wifi.json")),
        "plug" => read_json(&root.run("plug.json")),
        "update" => Some(read_json(&root.run("update.json")).unwrap_or(Value::Null)),
        "system" => Some(system(root)),
        _ => Some(web_alarms::ringtones(root)),
    }
}

fn system(root: &Root) -> Value {
    let first = |path: &str| root.text(path).and_then(|t| t.split_whitespace().next()?.parse::<f64>().ok());
    let meminfo = root.text("/proc/meminfo").unwrap_or_default();
    let memory = |key: &str| {
        let line = meminfo.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))?;
        line.split_whitespace().next()?.parse::<u64>().ok().map(|k| k * 1024)
    };
    let (total, free) = storage(&root.path("/userdata"));
    let os = root.text("/qingping/etc/os-release").unwrap_or_default();
    json!({
        "version": root.text("/opt/open-cgs2/VERSION").unwrap_or_else(|| "dev".into()),
        "uptime": first("/proc/uptime").map(|u| u as u64),
        "load": first("/proc/loadavg"),
        "memory": {"total": memory("MemTotal"), "available": memory("MemAvailable")},
        "storage": {"total": total, "free": free},
        "kernel": root.text("/proc/sys/kernel/osrelease"),
        "firmware": os.lines().next().map(|l| l.rsplit('=').next().unwrap_or(l).trim_matches('"').to_string()),
        "soc_temperature": first("/sys/class/thermal/thermal_zone0/temp").map(|t| (t / 100.0).round() / 10.0),
    })
}

/// Bytes of the file system at `path`, all and free.
#[allow(clippy::unnecessary_cast)] // The fields' types differ between systems.
fn storage(path: &str) -> (Option<u64>, Option<u64>) {
    let Ok(path) = std::ffi::CString::new(path) else { return (None, None) };
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut s) } != 0 {
        return (None, None);
    }
    (Some(s.f_blocks as u64 * s.f_frsize as u64), Some(s.f_bavail as u64 * s.f_frsize as u64))
}
