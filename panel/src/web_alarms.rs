//! The alarms on a phone: a web page on the device's own address, port 80. The screen shows its
//! link as a QR code (Settings → Phone, from /run/open-cgs2/web.json: `{"url", "qr": ["0110…",
//! …], "away": {"url", "qr", "panel"} or null}`; `away` is the control panel of link/, which has a
//! password of its own, or else this page through the relay of relay.rs). The link ends in a key, made
//! once and kept in /userdata/open-cgs2/web-key; without it the API answers 401.
//!
//! `GET /api/alarms` gives `{"alarms", "ringtones"}`; `POST /api/alarms` takes `{"op": "save",
//! "alarm": {…}}`, `{"op": "enable", "id", "on"}` or `{"op": "remove", "id"}` and answers with the
//! new list. The screen owns the alarms (AlarmManager.qml): a change goes to it as a one-command
//! list in /run/open-cgs2/alarm-cmd, and it answers in /run/open-cgs2/alarm-ack with the
//! command's number and its alarms.
use crate::link::Server;
use crate::root::{persist, read_json, Root};
use crate::{log, relay};
use serde_json::{json, Value};
use std::io::Read;
use std::net::{IpAddr, TcpListener, UdpSocket};
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use web::{error, same, Answer, Request};

const PORT: u16 = 80;
const KEY: &str = "/userdata/open-cgs2/web-key";
const INFO: &str = "/run/open-cgs2/web.json";
/// In /run/open-cgs2.
const CMD: &str = "alarm-cmd";
const ACK: &str = "alarm-ack";
const ALARMS: &str = "/userdata/open-cgs2/alarms.json";
/// The firmware's ringtones, or the one out of the stock app, as RingtoneManager.qml looks.
const RINGTONES: [&str; 2] = ["/qingping/data/resources/ringtones.json", "/opt/open-cgs2/ui/stock/ringtones/ringtones.json"];
pub const MAX_BODY: usize = 4 * 1024;
const MAX_CLIENTS: usize = 8;
/// The screen looks for a command every second.
const ACK_TIMEOUT: Duration = Duration::from_secs(6);

/// A command from the phone as the screen gets it, or None when anything in it is out of range.
fn command(v: &Value, ringtones: &Value) -> Option<Value> {
    let id = |v: &Value| v.as_u64().filter(|n| *n <= i32::MAX as u64);
    match v["op"].as_str()? {
        "remove" => Some(json!({"op": "remove", "id": id(&v["id"])?})),
        "enable" => Some(json!({"op": "enable", "id": id(&v["id"])?, "on": v["on"].as_bool()?})),
        "save" => {
            let a = &v["alarm"];
            let mut days: Vec<u64> =
                a["repeatDays"].as_array()?.iter().map(|d| d.as_u64().filter(|d| (1..=7).contains(d))).collect::<Option<_>>()?;
            days.sort_unstable();
            days.dedup();
            let ringtone = a["ringtoneKey"].as_str()?;
            let known = ringtones.as_array()?.iter().any(|r| r["key"] == ringtone);
            (known || ringtone.is_empty()).then_some(())?;
            Some(json!({
                "op": "save",
                // 0 is a new alarm.
                "id": id(&a["alarmId"])?,
                "hour": a["hour"].as_u64().filter(|h| *h < 24)?,
                "minute": a["minute"].as_u64().filter(|m| *m < 60)?,
                "repeatDays": days,
                "delay": a["delay"].as_bool()?,
                "ringtoneKey": ringtone,
            }))
        }
        _ => None,
    }
}

pub fn ringtones(root: &Root) -> Value {
    let list = |path: &&str| {
        let v = read_json(&root.path(path))?;
        let l: Vec<Value> = v["data"].as_array()?.iter().map(|r| json!({"key": r["key"], "name": r["name_en"]})).collect();
        (!l.is_empty()).then_some(json!(l))
    };
    RINGTONES.iter().find_map(list).unwrap_or(json!([]))
}

fn alarms() -> Option<Value> {
    if !std::path::Path::new(ALARMS).exists() {
        return Some(json!([]));
    }
    // The screen writes the file in place, so a read may catch it half-written.
    (0..5).find_map(|i| {
        thread::sleep(Duration::from_millis(50 * i));
        read_json(ALARMS).filter(Value::is_array)
    })
}

/// Has the screen carry `cmd` out; the alarms after it, or None when the screen does not answer.
pub fn apply(root: &Root, mut cmd: Value) -> Option<Value> {
    static TURN: Mutex<u64> = Mutex::new(0);
    let mut last = TURN.lock().unwrap_or_else(|e| e.into_inner());
    // Rises across restarts of panel too: the screen skips numbers it has had.
    let n = (SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis()) as u64).max(*last + 1);
    *last = n;
    cmd["n"] = json!(n);
    persist(&root.run(CMD), json!([cmd]).to_string().as_bytes(), 0o600).ok()?;
    let deadline = Instant::now() + ACK_TIMEOUT;
    let answer = loop {
        thread::sleep(Duration::from_millis(100));
        if let Some(a) = read_json(&root.run(ACK)).filter(|a| a["n"] == n) {
            break Some(a["alarms"].clone());
        }
        if Instant::now() >= deadline {
            break None;
        }
    };
    let _ = persist(&root.run(CMD), b"[]", 0o600);
    answer
}

/// What a request gets, whether from this network or through the relay.
pub fn answer(r: &Request, key: &str) -> Answer {
    match (r.method.as_str(), r.path.as_str()) {
        ("GET", "/") => return (200, web::HTML, web::PAGE.into()),
        (_, "/api/alarms") => {}
        _ => return error(404, "not found"),
    }
    if !same(&r.key, key) {
        return error(401, "key");
    }
    let root = Root::new("/");
    let tones = ringtones(&root);
    let list = match r.method.as_str() {
        "GET" => alarms(),
        "POST" => match serde_json::from_slice(&r.body).ok().and_then(|v| command(&v, &tones)) {
            Some(c) => apply(&root, c),
            None => return error(400, "bad command"),
        },
        _ => return error(405, "method"),
    };
    match list {
        Some(l) => (200, web::JSON, json!({"alarms": l, "ringtones": tones}).to_string()),
        None => error(503, "screen"),
    }
}

fn load_key() -> std::io::Result<String> {
    if let Ok(k) = std::fs::read_to_string(KEY) {
        if k.trim().len() == 32 {
            let _ = std::fs::set_permissions(KEY, std::fs::Permissions::from_mode(0o600));
            return Ok(k.trim().into());
        }
    }
    let mut b = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    let key: String = b.iter().map(|b| format!("{b:02x}")).collect();
    persist(KEY, key.as_bytes(), 0o600)?;
    Ok(key)
}

/// The address the LAN sees; connecting a UDP socket sends nothing.
fn address() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    s.local_addr().ok().map(|a| a.ip()).filter(|a| !a.is_unspecified())
}

/// The QR code's rows, a character a module.
fn qr(url: &str) -> Vec<String> {
    let Ok(code) = qrcode::QrCode::with_error_correction_level(url, qrcode::EcLevel::M) else { return Vec::new() };
    let dark: Vec<bool> = code.to_colors().into_iter().map(|c| c == qrcode::Color::Dark).collect();
    dark.chunks(code.width()).map(|r| r.iter().map(|d| if *d { '1' } else { '0' }).collect()).collect()
}

/// Keeps web.json on the device's current address and relay.
fn announce(key: &str) {
    let mut shown = None;
    loop {
        let panel = Server::load(&Root::new("/")).map(|s| format!("{}/", s.url));
        let now = (address(), panel.is_some(), panel.or_else(|| relay::Relay::load().map(|r| r.url)));
        if shown.as_ref() != Some(&now) {
            let link = |url: String| json!({"qr": qr(&format!("{url}#{key}")), "url": url});
            let mut v = now.0.map_or(json!({"url": "", "qr": []}), |ip| link(format!("http://{ip}/")));
            v["away"] = match now.2.clone() {
                // The panel asks for its password: the alarms' key stays here.
                Some(url) if now.1 => json!({"qr": qr(&url), "url": url, "panel": true}),
                url => url.map_or(Value::Null, link),
            };
            match persist(INFO, v.to_string().as_bytes(), 0o600) {
                Ok(()) => shown = Some(now),
                Err(e) => log(format!("{INFO}: {e}")),
            }
        }
        thread::sleep(Duration::from_secs(10));
    }
}

pub fn run() {
    let root = Root::new("/");
    let _ = persist(&root.run(CMD), b"[]", 0o600);
    let key: Arc<str> = match load_key() {
        Ok(k) => k.into(),
        Err(e) => return log(format!("web: {KEY}: {e}")),
    };
    relay::run(key.clone());
    let k = key.clone();
    thread::spawn(move || {
        let listener = loop {
            match TcpListener::bind(("0.0.0.0", PORT)) {
                Ok(l) => break l,
                Err(e) => log(format!("web: port {PORT}: {e}")),
            }
            thread::sleep(Duration::from_secs(30));
        };
        thread::spawn(move || announce(&k));
        static CLIENTS: AtomicUsize = AtomicUsize::new(0);
        for s in listener.incoming() {
            let Ok(s) = s else {
                thread::sleep(Duration::from_millis(200));
                continue;
            };
            if CLIENTS.load(Ordering::Relaxed) >= MAX_CLIENTS {
                continue;
            }
            CLIENTS.fetch_add(1, Ordering::Relaxed);
            let key = key.clone();
            thread::spawn(move || {
                web::serve(s, MAX_BODY, |r| answer(r, &key));
                CLIENTS.fetch_sub(1, Ordering::Relaxed);
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_for_the_key() {
        let r = |method: &str, path: &str, key: &str| Request { method: method.into(), path: path.into(), key: key.into(), body: b"{}".to_vec() };
        assert!(answer(&r("GET", "/", ""), "k").0 == 200);
        assert!(answer(&r("GET", "/api/alarms", ""), "k").0 == 401);
        assert!(answer(&r("POST", "/api/alarms", "x"), "k").0 == 401);
        assert!(answer(&r("POST", "/api/alarms", "k"), "k").0 == 400);
        assert!(answer(&r("GET", "/etc/passwd", "k"), "k").0 == 404);
    }

    #[test]
    fn checks_commands() {
        let tones = json!([{"key": "a1", "name": "Bell"}]);
        let save = |h: u64, days: Value, tone: &str| {
            command(&json!({"op": "save", "alarm": {"alarmId": 0, "hour": h, "minute": 5, "repeatDays": days, "delay": true, "ringtoneKey": tone}}), &tones)
        };
        assert_eq!(save(7, json!([5, 1, 1]), "a1").unwrap()["repeatDays"], json!([1, 5]));
        assert!(save(7, json!([]), "").is_some());
        assert!(save(24, json!([]), "a1").is_none() && save(7, json!([0]), "a1").is_none() && save(7, json!([]), "../x").is_none());
        assert!(command(&json!({"op": "enable", "id": 1}), &tones).is_none());
        assert!(command(&json!({"op": "remove", "id": 1}), &tones).is_some());
    }

    #[test]
    fn draws_a_square_code() {
        let rows = qr("http://192.168.1.20/#0123456789abcdef0123456789abcdef");
        assert!(rows.len() > 20 && rows.iter().all(|r| r.len() == rows.len()));
        assert!(rows[0].starts_with("1111111"));
    }
}
