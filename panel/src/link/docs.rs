//! The settings' documents (docs/panel.md): how each is read from the files the screen, sensord and
//! the scripts use, checked, and written back to them.
use crate::link::ui::Ui;
use crate::root::{persist, read_json, Root};
use crate::web_alarms;
use serde_json::{json, Map, Value};
use std::path::Path;

pub const NAMES: [&str; 14] = [
    "screen", "alarms", "sound", "ventilation", "ui", "market", "portfolio", "location", "github", "spotify", "fetch", "config",
    "calibration", "system",
];
const PAGES: [&str; 6] = ["crypto", "rates", "github", "omniflow", "spotify", "plug"];
const ISLAND: [&str; 4] = ["update", "alarm", "music", "co2"];
const IDLE: [i64; 6] = [0, 1, 5, 10, 15, 30];

/// Takes values out of a document, noting the first that is not what it should be: a document from
/// the server is then refused, one from a file gets the default there.
#[derive(Default)]
struct Check {
    error: Option<String>,
}

/// Whole numbers without a fraction, so that 5 and 5.0 are the same document.
pub fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

impl Check {
    fn fail(&mut self, what: impl Into<String>) {
        self.error.get_or_insert(what.into());
    }

    fn bool(&mut self, v: &Value, key: &str, default: bool) -> bool {
        match &v[key] {
            Value::Null => default,
            Value::Bool(b) => *b,
            _ => {
                self.fail(format!("{key}: not true or false"));
                default
            }
        }
    }

    fn num(&mut self, v: &Value, key: &str, default: f64, (low, high): (f64, f64)) -> f64 {
        match &v[key] {
            Value::Null => default,
            n => n.as_f64().map(|n| n.clamp(low, high)).unwrap_or_else(|| {
                self.fail(format!("{key}: not a number"));
                default
            }),
        }
    }

    fn int(&mut self, v: &Value, key: &str, default: i64, (low, high): (i64, i64)) -> i64 {
        self.num(v, key, default as f64, (low as f64, high as f64)).round() as i64
    }

    fn text(&mut self, v: &Value, key: &str, default: &str) -> String {
        match &v[key] {
            Value::Null => default.into(),
            Value::String(s) if s.len() <= 4096 && !s.chars().any(char::is_control) => s.clone(),
            _ => {
                self.fail(format!("{key}: not a line of text"));
                default.into()
            }
        }
    }

    /// Text of the characters in `ok` only, 1 to `max` long.
    fn word(&mut self, v: &Value, key: &str, max: usize, ok: impl Fn(char) -> bool) -> Option<String> {
        let s = v[key].as_str().filter(|s| !s.is_empty() && s.len() <= max && s.chars().all(ok)).map(String::from);
        if s.is_none() {
            self.fail(format!("{key}: not valid"));
        }
        s
    }

    /// "HH:MM", with zeros in front.
    fn time(&mut self, v: &Value, key: &str, default: &str) -> String {
        match &v[key] {
            Value::Null => default.into(),
            t => t.as_str().and_then(minutes).map(hhmm).unwrap_or_else(|| {
                self.fail(format!("{key}: not HH:MM"));
                default.into()
            }),
        }
    }

    /// `v[key]` as a list, None without one.
    fn list<'a>(&mut self, v: &'a Value, key: &str) -> Option<&'a Vec<Value>> {
        match &v[key] {
            Value::Null => None,
            Value::Array(l) => Some(l),
            _ => {
                self.fail(format!("{key}: not a list"));
                None
            }
        }
    }
}

/// Minutes after midnight of "HH:MM".
pub fn minutes(t: &str) -> Option<u32> {
    let (h, m) = t.trim().split_once(':')?;
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

fn hhmm(m: u32) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}

fn window(s: &str) -> Option<String> {
    let (from, until) = s.split_once('-')?;
    Some(format!("{}-{}", hhmm(minutes(from)?), hhmm(minutes(until)?)))
}

fn id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// `v` as document `name`: the defaults filled in, numbers brought into range, and what was wrong
/// with it, if anything was.
pub fn clean(name: &str, v: &Value) -> (Value, Option<String>) {
    let mut c = Check::default();
    if !(v.is_null() || if name == "alarms" { v.is_array() } else { v.is_object() }) {
        c.fail("the wrong kind of value");
    }
    let value = match name {
        "screen" => screen(&mut c, v),
        "alarms" => alarms(&mut c, v),
        "sound" => json!({
            "alarm": c.int(v, "alarm", 100, (0, 100)),
            "alert": c.int(v, "alert", 60, (0, 100)),
            "snooze_minutes": c.int(v, "snooze_minutes", 9, (1, 60)),
            "swell_seconds": c.int(v, "swell_seconds", 15, (0, 120)),
            "voice": c.int(v, "voice", 60, (0, 100)),
            "voice_night": c.int(v, "voice_night", 20, (0, 100)),
        }),
        "ventilation" => {
            let limit = c.int(v, "limit", 1000, (400, 10000));
            json!({
                "on": c.bool(v, "on", true),
                "limit": limit,
                "rearm": c.int(v, "rearm", 850.min(limit - 1), (0, limit - 1)),
                "repeat_minutes": c.int(v, "repeat_minutes", 45, (1, 1440)),
                "quiet": {"from": c.time(&v["quiet"], "from", "00:00"), "to": c.time(&v["quiet"], "to", "08:00")},
            })
        }
        "ui" => ui(&mut c, v),
        "market" => market(&mut c, v),
        "portfolio" => portfolio(&mut c, v),
        "location" => json!({
            "city": c.text(v, "city", "Saint Petersburg"),
            "latitude": number(c.num(v, "latitude", 59.9386, (-90.0, 90.0))),
            "longitude": number(c.num(v, "longitude", 30.3141, (-180.0, 180.0))),
        }),
        "github" => {
            let user = c.text(v, "user", "");
            if !user.chars().all(id_char) {
                c.fail("user: not a GitHub name");
            }
            let repos: Vec<String> = c
                .list(v, "repos")
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|r| !r.is_empty() && r.chars().all(|c| id_char(c) || c == '.'))
                .take(3)
                .map(String::from)
                .collect();
            json!({"user": user, "token": c.text(v, "token", ""), "repos": repos})
        }
        "spotify" => json!({
            "client_id": c.text(v, "client_id", ""),
            "client_secret": c.text(v, "client_secret", ""),
            "refresh_token": c.text(v, "refresh_token", ""),
        }),
        "fetch" => fetch(&mut c, v),
        "config" => config(&mut c, v),
        "calibration" => json!({
            "humidity_scale": number(c.num(v, "humidity_scale", 0.9, (0.5, 1.5))),
            "temperature_offset": number(c.num(v, "temperature_offset", 0.0, (-10.0, 10.0))),
            "humidity_offset": number(c.num(v, "humidity_offset", 0.0, (-20.0, 20.0))),
        }),
        "system" => system(&mut c, v),
        _ => {
            c.fail("no such document");
            Value::Null
        }
    };
    (value, c.error)
}

fn screen(c: &mut Check, v: &Value) -> Value {
    let mut idle = |key: &str, default: i64| {
        let m = c.int(v, key, default, (0, 30));
        // The nearest the screen's settings offer; only 0 is never.
        IDLE.into_iter().filter(|i| (*i == 0) == (m == 0)).min_by_key(|i| (i - m).abs()).unwrap_or(default)
    };
    let (idle, idle_charging) = (idle("idle", 5), idle("idle_charging", 0));
    let n = &v["night"];
    json!({
        "auto": c.bool(v, "auto", true),
        "level": c.int(v, "level", 500, (20, 1000)),
        "idle": idle,
        "idle_charging": idle_charging,
        "night": {"on": c.bool(n, "on", false), "from": c.time(n, "from", "00:00"), "to": c.time(n, "to", "08:00")},
    })
}

fn alarms(c: &mut Check, v: &Value) -> Value {
    let mut out: Vec<Value> = Vec::new();
    for a in v.as_array().into_iter().flatten().take(100) {
        let id = a["alarmId"].as_u64().filter(|i| (1..=i32::MAX as u64).contains(i) && !out.iter().any(|o| o["alarmId"] == *i));
        let (hour, minute) = (a["hour"].as_u64().filter(|h| *h < 24), a["minute"].as_u64().filter(|m| *m < 60));
        let days: Option<Vec<u64>> =
            a["repeatDays"].as_array().map_or(Some(Vec::new()), |l| l.iter().map(|d| d.as_u64().filter(|d| (1..=7).contains(d))).collect());
        let (Some(id), Some(hour), Some(minute), Some(mut days)) = (id, hour, minute, days) else {
            c.fail("an alarm that is not valid");
            continue;
        };
        days.sort_unstable();
        days.dedup();
        let tone = c.text(a, "ringtoneKey", "");
        out.push(json!({
            "alarmId": id, "hour": hour, "minute": minute, "displayTime": format!("{hour:02}:{minute:02}"), "repeatDays": days,
            "onoff": c.bool(a, "onoff", true), "delay": c.bool(a, "delay", true),
            // It names a file.
            "ringtoneKey": if tone.chars().all(id_char) { tone } else { String::new() },
        }));
    }
    out.sort_by_key(|a| a["hour"].as_u64().unwrap_or(0) * 60 + a["minute"].as_u64().unwrap_or(0));
    json!(out)
}

fn ui(c: &mut Check, v: &Value) -> Value {
    let mut pages: Vec<Value> = Vec::new();
    for p in c.list(v, "pages").into_iter().flatten() {
        match PAGES.iter().find(|i| p["id"] == **i) {
            Some(id) if !pages.iter().any(|q| q["id"] == *id) => {
                let on = c.bool(p, "on", true);
                pages.push(json!({"id": id, "on": on}));
            }
            Some(_) => {}
            None => c.fail("pages: no such page"),
        }
    }
    for id in PAGES {
        if !pages.iter().any(|q| q["id"] == id) {
            pages.push(json!({"id": id, "on": true}));
        }
    }
    let island: Map<String, Value> = ISLAND.iter().map(|k| (k.to_string(), json!(c.bool(&v["island"], k, true)))).collect();
    json!({
        "clock24": c.bool(v, "clock24", true),
        "battery_percentage": c.bool(v, "battery_percentage", true),
        "pages": pages,
        "island": island,
    })
}

fn market(c: &mut Check, v: &Value) -> Value {
    let upper = |ch: char| ch.is_ascii_uppercase() || ch.is_ascii_digit();
    let mut coins = Vec::new();
    for x in c.list(v, "coins").into_iter().flatten().take(6) {
        if let (Some(symbol), Some(pair)) = (c.word(x, "symbol", 12, upper), c.word(x, "pair", 24, upper)) {
            coins.push(json!({"name": c.text(x, "name", &symbol), "symbol": symbol, "pair": pair}));
        }
    }
    let mut currencies = Vec::new();
    for x in c.list(v, "currencies").into_iter().flatten().take(6) {
        if let Some(code) = c.word(x, "code", 3, upper) {
            currencies.push(json!({"name": c.text(x, "name", &code), "code": code}));
        }
    }
    if coins.is_empty() {
        coins = [("BTC", "Bitcoin"), ("ETH", "Ethereum"), ("SOL", "Solana")]
            .map(|(s, n)| json!({"symbol": s, "pair": format!("{s}USDT"), "name": n}))
            .into();
    }
    if currencies.is_empty() {
        currencies = [("USD", "US Dollar"), ("EUR", "Euro"), ("CNY", "Chinese Yuan")].map(|(s, n)| json!({"code": s, "name": n})).into();
    }
    json!({"coins": coins, "currencies": currencies})
}

fn portfolio(c: &mut Check, v: &Value) -> Value {
    let mut out = Map::new();
    for (k, e) in v.as_object().into_iter().flatten() {
        let symbol = k.to_uppercase();
        let amount = e.as_f64().or(e["amount"].as_f64()).filter(|a| *a >= 0.0);
        let good = !symbol.is_empty() && symbol.len() <= 12 && symbol.chars().all(|c| c.is_ascii_alphanumeric());
        let (true, Some(amount)) = (good, amount) else {
            c.fail(format!("{k}: not a coin and an amount"));
            continue;
        };
        let mut entry = json!({"amount": number(amount)});
        if let Some(cost) = e["cost"].as_f64().filter(|c| *c > 0.0) {
            entry["cost"] = number(cost);
        }
        out.insert(symbol, entry);
    }
    Value::Object(out)
}

fn fetch(c: &mut Check, v: &Value) -> Value {
    let mut out = Map::new();
    for (name, r) in v.as_object().into_iter().flatten() {
        let url = c.text(r, "url", "");
        if name.is_empty() || !name.chars().all(id_char) || !(url.starts_with("https://") || url.starts_with("http://")) {
            c.fail(format!("{name}: needs a plain name and an http(s) URL"));
            continue;
        }
        let mut headers = Map::new();
        for k in r["headers"].as_object().into_iter().flat_map(Map::keys) {
            if k.is_empty() || !k.chars().all(id_char) {
                c.fail(format!("{name}: a header's name is not valid"));
                continue;
            }
            headers.insert(k.clone(), json!(c.text(&r["headers"], k, "")));
        }
        out.insert(name.clone(), json!({"url": url, "headers": headers, "every": c.int(r, "every", 300, (15, 86400))}));
    }
    Value::Object(out)
}

fn config(c: &mut Check, v: &Value) -> Value {
    let (d, m) = (&v["device"], &v["mqtt"]);
    let mqtt = if m["host"].as_str().is_some_and(|h| !h.is_empty()) {
        let tls = c.bool(m, "tls", false);
        json!({
            "host": c.text(m, "host", ""),
            "port": c.int(m, "port", if tls { 8883 } else { 1883 }, (1, 65535)),
            "username": c.text(m, "username", ""),
            "password": c.text(m, "password", ""),
            "tls": tls,
            "ca": c.text(m, "ca", ""),
            "interval": c.int(m, "interval", 15, (2, 3600)),
            "discovery_prefix": c.text(m, "discovery_prefix", "homeassistant"),
        })
    } else {
        Value::Null
    };
    let night = c.text(&v["particulate"], "night", "22:00-08:30");
    let night = window(&night).unwrap_or_else(|| {
        c.fail("night: not HH:MM-HH:MM");
        "22:00-08:30".into()
    });
    json!({
        "device": {"name": c.text(d, "name", "CGS2"), "area": c.text(d, "area", "")},
        "mqtt": mqtt,
        "particulate": {"night": night},
    })
}

fn system(c: &mut Check, v: &Value) -> Value {
    let tz = c.text(v, "timezone", "Europe/Moscow");
    let tz = if zone_name(&tz) {
        tz
    } else {
        c.fail("timezone: not a zone's name");
        "Europe/Moscow".into()
    };
    let ntp = c.text(v, "ntp_server", "");
    if !ntp.chars().all(|c| id_char(c) || c == '.' || c == ':') || ntp.starts_with('-') {
        c.fail("ntp_server: not a host");
    }
    let u = &v["updates"];
    let from = c.text(u, "from", "");
    let good = |c: char| id_char(c) || c == '.' || c == '/';
    let parts: Vec<&str> = from.split(' ').collect();
    if !from.is_empty() && !(parts.len() == 2 && parts[0].split('/').count() == 2 && parts.iter().all(|p| !p.is_empty() && p.chars().all(good))) {
        c.fail("updates.from: not OWNER/REPO TAG");
    }
    json!({
        "timezone": tz,
        "ntp_server": ntp,
        "updates": {"on": c.bool(u, "on", true), "from": from},
        "perf_overlay": c.bool(v, "perf_overlay", false),
        "new_year": c.bool(v, "new_year", true),
    })
}

fn zone_name(tz: &str) -> bool {
    !tz.is_empty() && tz.len() < 64 && tz.split('/').all(|p| !p.is_empty() && p.chars().all(|c| id_char(c) || c == '+'))
}

/// The files document `name` is read from; the first is the one written.
pub fn files(root: &Root, name: &str) -> Vec<String> {
    let own = root.state(&format!("{name}.json"));
    match name {
        "calibration" => vec![own, root.state("config.json")],
        "system" => vec![own, root.path("/etc/timezone"), root.state("ntp-server"), root.state("update-from"), root.state("perf")],
        _ => vec![own],
    }
}

/// The document as the device has it now, or None while a file is half-written: the screen writes
/// them in place.
pub fn read(root: &Root, name: &str) -> Option<Value> {
    let load = |path: &str| match std::fs::read_to_string(path) {
        Ok(t) => serde_json::from_str::<Value>(&t).ok(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Value::Null),
        Err(_) => None,
    };
    let mut v = load(&root.state(&format!("{name}.json")))?;
    match name {
        "calibration" => {
            let mut base = load(&root.state("config.json"))?["calibration"].take();
            merge(&mut base, &v);
            v = base;
        }
        "system" => {
            let line = |f: &str| root.text(&format!("/userdata/open-cgs2/{f}")).unwrap_or_default();
            let from = line("update-from");
            let on = from != "off";
            let kept = v["updates"]["from"].as_str().unwrap_or("").to_string();
            v = json!({
                "timezone": root.text("/etc/timezone").filter(|t| zone_name(t)),
                "ntp_server": line("ntp-server"),
                "updates": {"on": on, "from": if on { from } else { kept }},
                "perf_overlay": !line("perf").is_empty(),
                "new_year": v["new_year"],
            });
        }
        _ => {}
    }
    Some(clean(name, &v).0)
}

/// `new` over `old`: what only `old` has is kept.
fn merge(old: &mut Value, new: &Value) {
    match (old, new) {
        (Value::Object(o), Value::Object(n)) => {
            for (k, v) in n.iter().filter(|(_, v)| !v.is_null()) {
                merge(o.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (_, Value::Null) => {}
        (o, n) => *o = n.clone(),
    }
}

/// Makes `value`, as `clean` gives it, the device's. Whether the clock's zone changed, which every
/// program reads once and so needs them restarted.
pub fn apply(root: &Root, ui: &Ui, name: &str, value: &Value) -> Result<bool, String> {
    let io = |e: std::io::Error| e.to_string();
    let path = root.state(&format!("{name}.json"));
    if read(root, name).as_ref() == Some(value) && Path::new(&path).exists() {
        return Ok(false);
    }
    let mut zone = false;
    match name {
        "alarms" => match web_alarms::apply(root, json!({"op": "replace", "alarms": value})) {
            Some(_) => return Ok(false),
            // Nobody else would write the file.
            None if !root.real() || !screen_runs() => persist(&path, value.to_string().as_bytes(), 0o600).map_err(io)?,
            None => return Err("the screen does not answer".into()),
        },
        // Whole: a coin or a request that is gone is gone.
        "portfolio" | "fetch" | "market" => persist(&path, value.to_string().as_bytes(), 0o600).map_err(io)?,
        _ => {
            let old = match std::fs::read_to_string(&path) {
                Ok(t) => serde_json::from_str(&t).unwrap_or_default(),
                Err(_) => Value::Null,
            };
            let mut all = if old.is_object() { old } else { json!({}) };
            if name == "config" {
                if value["mqtt"].is_null() {
                    all.as_object_mut().map(|o| o.remove("mqtt"));
                }
                forget_pm_window(root, value)?;
            }
            if name == "system" {
                zone = apply_system(root, value)?;
            }
            merge(&mut all, value);
            persist(&path, all.to_string().as_bytes(), 0o600).map_err(io)?;
        }
    }
    if name == "config" {
        // The supervisor starts it again; it closes the watchdog on the way out.
        root.system(&["killall", "sensord"]);
    }
    ui.changed(name);
    Ok(zone)
}

fn screen_runs() -> bool {
    std::process::Command::new("pidof").arg("qmlscene").output().is_ok_and(|o| o.status.success())
}

/// A night window once set on the screen would win over config.json's in sensord.
fn forget_pm_window(root: &Root, value: &Value) -> Result<(), String> {
    let path = root.state("pm.state");
    let Ok(text) = std::fs::read_to_string(&path) else { return Ok(()) };
    if read(root, "config").is_some_and(|c| c["particulate"] == value["particulate"]) || !text.contains("window=") {
        return Ok(());
    }
    let rest: String = text.lines().filter(|l| !l.starts_with("window=")).map(|l| format!("{l}\n")).collect();
    persist(&path, rest.as_bytes(), 0o600).map_err(|e| e.to_string())
}

/// The files the scripts read. Whether the zone changed.
fn apply_system(root: &Root, v: &Value) -> Result<bool, String> {
    let old = read(root, "system").unwrap_or_default();
    let put = |name: &str, text: &str| {
        let path = root.state(name);
        let done = if text.is_empty() { std::fs::remove_file(&path) } else { persist(&path, format!("{text}\n").as_bytes(), 0o644) };
        match done {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{name}: {e}")),
            _ => Ok(()),
        }
    };
    let zone = old["timezone"] != v["timezone"];
    if zone {
        set_zone(root, v["timezone"].as_str().unwrap_or_default())?;
    }
    if old["ntp_server"] != v["ntp_server"] {
        put("ntp-server", v["ntp_server"].as_str().unwrap_or_default())?;
        root.system(&["killall", "ntpd"]);
    }
    let on = v["updates"]["on"] == true;
    put("update-from", if on { v["updates"]["from"].as_str().unwrap_or_default() } else { "off" })?;
    put("perf", if v["perf_overlay"] == true { "1" } else { "" })?;
    Ok(zone)
}

/// UTC as a zone file. The stock app set the zone with `cp … /etc/localtime`, which on this
/// firmware is a link to Etc/UTC, so that file and its other names hold the last zone it set.
fn utc() -> Vec<u8> {
    let mut b = b"TZif2".to_vec();
    b.resize(44, 0);
    (b[39], b[43]) = (1, 4);
    b.extend([0, 0, 0, 0, 0, 0]);
    b.extend(b"UTC\0");
    let one = b.clone();
    b.extend(one);
    b.extend(b"\nUTC0\n");
    b
}

/// As the stock app keeps it: /etc/localtime and /etc/timezone, and a copy of both in /data/etc.
fn set_zone(root: &Root, tz: &str) -> Result<(), String> {
    let name = tz.rsplit('/').next().unwrap_or(tz);
    let known = !tz.contains('/') || tz.starts_with("Etc/");
    let data = if known && ["UTC", "UCT", "Zulu", "Universal"].contains(&name) {
        utc()
    } else {
        match std::fs::read(root.path(&format!("/usr/share/zoneinfo/{tz}"))) {
            Ok(d) if d.starts_with(b"TZif") => d,
            Err(_) if !root.real() => utc(),
            _ => return Err(format!("the device has no time zone {tz}")),
        }
    };
    // A rename replaces the link instead of writing through it.
    let put = |f: &str, d: &[u8]| persist(&root.path(f), d, 0o644).map_err(|e| format!("{f}: {e}"));
    put("/etc/localtime", &data)?;
    put("/etc/timezone", format!("{tz}\n").as_bytes())?;
    for (f, d) in [("/userdata/etc/localtime", &data[..]), ("/userdata/etc/timezone", format!("{tz}\n").as_bytes())] {
        let _ = put(f, d);
    }
    Ok(())
}

/// The secrets on the device, to keep out of the logs.
pub fn secrets(root: &Root) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |v: &Value| out.extend(v.as_str().filter(|s| s.len() >= 6).map(String::from));
    let doc = |n: &str| read(root, n).unwrap_or_default();
    add(&doc("config")["mqtt"]["password"]);
    add(&doc("github")["token"]);
    let spotify = doc("spotify");
    add(&spotify["client_secret"]);
    add(&spotify["refresh_token"]);
    for r in doc("fetch").as_object().into_iter().flat_map(Map::values) {
        for h in r["headers"].as_object().into_iter().flat_map(Map::values) {
            add(h);
            // The token alone too, without "Bearer".
            add(&json!(h.as_str().unwrap_or("").rsplit(' ').next()));
        }
    }
    for f in ["server.json", "relay.json"] {
        add(&read_json(&root.state(f)).unwrap_or_default()["token"]);
    }
    add(&json!(root.text("/userdata/open-cgs2/web-key")));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::tests::device;

    #[test]
    fn defaults_are_the_contracts() {
        for name in NAMES {
            let empty = if name == "alarms" { json!([]) } else { json!({}) };
            let (v, error) = clean(name, &empty);
            assert_eq!(error, None, "{name}");
            // Cleaning again changes nothing.
            assert_eq!(clean(name, &v), (v.clone(), None), "{name}");
        }
        assert_eq!(clean("config", &json!({})).0["mqtt"], Value::Null);
        assert_eq!(clean("ui", &json!({})).0["pages"].as_array().unwrap().len(), 6);
    }

    #[test]
    fn clamps_and_refuses() {
        let v = clean("screen", &json!({"level": 5, "idle": 7, "idle_charging": 0, "night": {"from": "7:05"}})).0;
        assert_eq!((&v["level"], &v["idle"], &v["idle_charging"], &v["night"]["from"]), (&json!(20), &json!(5), &json!(0), &json!("07:05")));
        assert!(clean("screen", &json!({"level": "x"})).1.is_some());
        assert!(clean("screen", &json!({"night": {"to": "25:00"}})).1.is_some());
        assert!(clean("screen", &json!([])).1.is_some());
        let v = clean("ventilation", &json!({"limit": 800, "rearm": 900})).0;
        assert_eq!(v["rearm"], 799);
        assert_eq!(clean("portfolio", &json!({"btc": 0.5, "ETH": {"amount": 2.0, "cost": 0}})).0, json!({"BTC": {"amount": 0.5}, "ETH": {"amount": 2}}));
        assert!(clean("fetch", &json!({"../x": {"url": "https://a.example"}})).1.is_some());
        assert!(clean("fetch", &json!({"x": {"url": "file:///etc/shadow"}})).1.is_some());
        assert!(clean("fetch", &json!({"x": {"url": "https://a.example", "headers": {"A": "b\nC: d"}}})).1.is_some());
        assert!(clean("system", &json!({"timezone": "../../etc/shadow"})).1.is_some());
        assert!(clean("system", &json!({"updates": {"from": "a/b $(x)"}})).1.is_some());
        assert!(clean("system", &json!({"updates": {"from": "a/b personal-latest"}})).1.is_none());
        let twice = json!([{"alarmId": 1, "hour": 7, "minute": 5}, {"alarmId": 1, "hour": 8, "minute": 0}]);
        let (v, e) = clean("alarms", &twice);
        assert!(e.is_some() && v.as_array().unwrap().len() == 1 && v[0]["displayTime"] == "07:05");
        assert_eq!(clean("alarms", &json!([{"alarmId": 1, "hour": 7, "minute": 5, "ringtoneKey": "../x"}])).0[0]["ringtoneKey"], "");
    }

    #[test]
    fn pages_keep_their_order_and_the_missing_come_last() {
        let v = clean("ui", &json!({"pages": [{"id": "plug", "on": false}, {"id": "github"}]})).0;
        let ids: Vec<&str> = v["pages"].as_array().unwrap().iter().filter_map(|p| p["id"].as_str()).collect();
        assert_eq!(ids, ["plug", "github", "crypto", "rates", "omniflow", "spotify"]);
        assert_eq!(v["pages"][0]["on"], false);
    }

    #[test]
    fn config_keeps_what_it_does_not_know() {
        let root = device("config");
        let ui = Ui::new(&root);
        std::fs::write(root.state("config.json"), r#"{"units": {"clock": "24h"}, "mqtt": {"host": "a", "x": 1}, "calibration": {"humidity_scale": 0.8}}"#).unwrap();
        std::fs::write(root.state("pm.state"), "enabled=1\nwindow=01:00-02:00\n").unwrap();
        let v = clean("config", &json!({"mqtt": {"host": "b", "tls": true}, "particulate": {"night": "23:00-07:00"}})).0;
        apply(&root, &ui, "config", &v).unwrap();
        let f = read_json(&root.state("config.json")).unwrap();
        assert_eq!((&f["units"]["clock"], &f["mqtt"]["x"], &f["mqtt"]["port"]), (&json!("24h"), &json!(1), &json!(8883)));
        assert_eq!(read(&root, "config"), Some(v.clone()));
        assert_eq!(std::fs::read_to_string(root.state("pm.state")).unwrap(), "enabled=1\n");
        assert_eq!(read(&root, "calibration").unwrap()["humidity_scale"], 0.8);
        apply(&root, &ui, "config", &clean("config", &json!({"mqtt": null})).0).unwrap();
        assert!(read_json(&root.state("config.json")).unwrap().get("mqtt").is_none());
    }

    #[test]
    fn system_is_the_scripts_files() {
        let root = device("system");
        let ui = Ui::new(&root);
        let want = clean("system", &json!({"timezone": "Asia/Tokyo", "ntp_server": "time.example", "updates": {"on": false, "from": "a/b c"}, "perf_overlay": true, "new_year": false})).0;
        assert_eq!(apply(&root, &ui, "system", &want), Ok(true));
        assert_eq!(root.text("/userdata/open-cgs2/update-from").as_deref(), Some("off"));
        assert_eq!(root.text("/etc/timezone").as_deref(), Some("Asia/Tokyo"));
        assert_eq!(read(&root, "system"), Some(want));
        let want = clean("system", &json!({"timezone": "Asia/Tokyo"})).0;
        assert_eq!(apply(&root, &ui, "system", &want), Ok(false));
        assert!(!Path::new(&root.state("update-from")).exists() && !Path::new(&root.state("perf")).exists());
        assert_eq!(read(&root, "system"), Some(want));
    }

    #[test]
    fn a_half_written_file_is_not_a_document() {
        let root = device("half");
        std::fs::write(root.state("sound.json"), "{\"alarm\": 5").unwrap();
        assert_eq!(read(&root, "sound"), None);
        std::fs::write(root.state("sound.json"), "").unwrap();
        assert_eq!(read(&root, "sound"), None);
    }
}
