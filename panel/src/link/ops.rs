//! What the server asks to be done now (docs/panel.md, Operations). Each answers once its request is
//! handed on; what restarts something happens after the answer has gone out.
use crate::link::docs;
use crate::link::ui::Ui;
use crate::root::{persist, Root};
use crate::{log, screen};
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom};
use std::thread;
use std::time::Duration;

const LOG_MAX: u64 = 128 * 1024;
const HISTORY_MAX: usize = 10_000;
/// Time for the answer to leave before the thing that carries it stops.
const AFTER: Duration = Duration::from_secs(1);

type Done = Result<Value, String>;

fn later(f: impl FnOnce() + Send + 'static) -> Done {
    thread::spawn(move || {
        thread::sleep(AFTER);
        f();
    });
    Ok(Value::Null)
}

fn text<'a>(args: &'a Value, key: &str, (low, high): (usize, usize)) -> Result<&'a str, String> {
    args[key]
        .as_str()
        .filter(|t| (low..=high).contains(&t.chars().count()) && !t.chars().any(char::is_control))
        .ok_or_else(|| format!("{key}: {low} to {high} characters"))
}

fn on(args: &Value) -> Result<bool, String> {
    args["on"].as_bool().ok_or_else(|| "on: not true or false".into())
}

/// Hands a command file over, unless the last one still waits.
fn hand(path: String, body: &str) -> Done {
    if std::path::Path::new(&path).exists() {
        return Err("busy with the last command".into());
    }
    persist(&path, body.as_bytes(), 0o600).map(|_| Value::Null).map_err(|e| e.to_string())
}

/// A Wi-Fi command, checked as wpa_cli needs it.
fn wifi(op: &str, args: &Value) -> Result<Value, String> {
    if op == "scan" {
        return Ok(json!({"op": "scan"}));
    }
    let ssid = text(args, "ssid", (1, 32))?;
    if ssid.len() > 32 {
        return Err("ssid: at most 32 bytes".into());
    }
    if op != "connect" {
        return Ok(json!({"op": op, "ssid": ssid}));
    }
    let key = args["key"].as_str().unwrap_or("WPA2");
    let psk = args["psk"].as_str().unwrap_or("");
    if psk.contains('"') || psk.chars().any(char::is_control) {
        return Err("psk: quotes are not supported".into());
    }
    let good = match key {
        "NONE" => psk.is_empty(),
        "WEP" => !psk.is_empty(),
        "WPA" | "WPA2" => (8..=63).contains(&psk.len()),
        "WPA3" => (1..=63).contains(&psk.len()),
        _ => return Err("key: NONE, WEP, WPA, WPA2 or WPA3".into()),
    };
    if !good {
        return Err("psk: the wrong length for this network".into());
    }
    Ok(json!({"op": "connect", "ssid": ssid, "psk": psk, "key": key}))
}

pub fn call(root: &Root, ui: &Ui, op: &str, args: &Value) -> Done {
    let root = root.clone();
    let done = |r: Result<(), String>| r.map(|_| Value::Null);
    match op {
        "screen" => {
            screen::switch(&root, on(args)?, "panel");
            Ok(Value::Null)
        }
        "reboot" => later(move || root.system(&["reboot"])),
        "poweroff" => later(move || if root.real() { screen::power_off() } else { root.system(&["poweroff"]) }),
        "restart_screen" => later(move || root.system(&["killall", "qmlscene"])),
        "restart_sensors" => later(move || root.system(&["killall", "sensord"])),
        "update_check" => done(std::fs::write(root.run("update-now"), "").map_err(|e| e.to_string())),
        "test_sound" => {
            let kind = args["kind"].as_str().filter(|k| ["alarm", "alert", "voice"].contains(k)).ok_or("kind: alarm, alert or voice")?;
            let ringtone = args["ringtone"].as_str().unwrap_or("");
            if !ringtone.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                return Err("ringtone: not a ringtone's key".into());
            }
            done(ui.command(json!({"op": "test_sound", "kind": kind, "ringtone": ringtone})))
        }
        "stop_sound" => done(ui.command(json!({"op": "stop_sound"}))),
        "fireworks" => {
            let on = on(args)?;
            if on {
                wake(&root);
            }
            done(ui.command(json!({"op": "fireworks", "on": on})))
        }
        "message" => {
            let text = args["text"].as_str().map(str::trim).filter(|t| (1..=200).contains(&t.chars().count())).ok_or("text: 1 to 200 characters")?;
            let text: String = text.chars().map(|c| if c.is_control() && c != '\n' { ' ' } else { c }).collect();
            let seconds = args["seconds"].as_f64().unwrap_or(15.0).clamp(3.0, 600.0);
            wake(&root);
            done(ui.command(json!({"op": "message", "text": text, "seconds": seconds})))
        }
        "wifi_scan" | "wifi_connect" | "wifi_select" | "wifi_forget" => {
            let cmd = wifi(&op[5..], args)?;
            hand(root.run("wifi-cmd"), &cmd.to_string())
        }
        "plug" => hand(root.run("plug-cmd"), if on(args)? { "on" } else { "off" }),
        "plug_pair" => {
            let code = text(args, "code", (11, 64))?;
            let digits = code.chars().filter(char::is_ascii_digit).count();
            if !code.starts_with("MT:") && digits != 11 && digits != 21 {
                return Err("code: 11 or 21 digits, or the QR code's MT:… text".into());
            }
            hand(root.run("plug-cmd"), &format!("pair {code}"))
        }
        "plug_unpair" => unpair(&root),
        "logs" => logs(&root, args),
        "history" => history(&root, args["since"].as_f64().unwrap_or(0.0) as i64),
        _ => Err("no such operation".into()),
    }
}

/// Lights the screen, as an alarm does.
fn wake(root: &Root) {
    if let Err(e) = std::fs::write(root.run("wake"), "panel") {
        log(format!("wake: {e}"));
    }
}

/// The plug has to be reached to forget us, which `plug unpair` does on a session of its own.
fn unpair(root: &Root) -> Done {
    if !root.real() {
        return hand(root.run("plug-cmd"), "unpair");
    }
    let out = std::process::Command::new("/opt/open-cgs2/plug").arg("unpair").output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(Value::Null);
    }
    let text = String::from_utf8_lossy(&out.stderr).into_owned();
    Err(text.trim().lines().last().unwrap_or("the plug did not answer").chars().take(200).collect())
}

fn logs(root: &Root, args: &Value) -> Done {
    let name = args["name"].as_str().filter(|n| ["supervisor", "sensord", "panel", "screen", "plug", "bt"].contains(n)).ok_or("name: no such log")?;
    let lines = args["lines"].as_f64().unwrap_or(200.0).clamp(1.0, 5000.0) as usize;
    let mut bytes = Vec::new();
    match std::fs::File::open(root.state(&format!("{name}.log"))) {
        Ok(mut f) => {
            let size = f.metadata().map_or(0, |m| m.len());
            // A little less than the limit, which the replacements below may add to.
            f.seek(SeekFrom::Start(size.saturating_sub(LOG_MAX - 8192))).and_then(|_| f.read_to_end(&mut bytes)).map_err(|e| e.to_string())?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    let all = String::from_utf8_lossy(&bytes);
    let mut last: Vec<&str> = all.lines().rev().take(lines).collect();
    last.reverse();
    let mut text = last.join("\n");
    for s in docs::secrets(root) {
        text = text.replace(&s, "[secret]");
    }
    if text.len() as u64 > LOG_MAX {
        let mut at = text.len() - LOG_MAX as usize;
        while !text.is_char_boundary(at) {
            at += 1;
        }
        text.drain(..at);
    }
    Ok(json!({"text": text}))
}

/// sensord's hourly rows since `since`, by the first file's columns.
fn history(root: &Root, since: i64) -> Done {
    let mut files: Vec<_> = std::fs::read_dir(root.state("hourly"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|e| e == "csv"))
        .collect();
    files.sort();
    let mut columns: Vec<String> = Vec::new();
    let mut rows: Vec<Value> = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        let mut lines = text.lines();
        let head: Vec<&str> = lines.next().unwrap_or("").split(',').collect();
        if head[0] != "time" {
            continue;
        }
        if columns.is_empty() {
            columns = head.iter().map(|c| c.to_string()).collect();
        }
        let at: Vec<Option<usize>> = columns.iter().map(|c| head.iter().position(|h| h == c)).collect();
        for l in lines {
            let v: Vec<Option<f64>> = l.split(',').map(|n| n.parse().ok()).collect();
            if v.len() == head.len() && v[0].is_some_and(|t| t as i64 >= since) {
                rows.push(at.iter().map(|i| i.and_then(|i| v[i]).map_or(Value::Null, docs::number)).collect());
            }
        }
    }
    let skip = rows.len().saturating_sub(HISTORY_MAX);
    Ok(json!({"columns": columns, "rows": rows.split_off(skip)}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::tests::device;
    use crate::root::read_json;

    #[test]
    fn checks_wifi_commands() {
        assert!(wifi("connect", &json!({"ssid": "Home", "psk": "short"})).is_err());
        assert!(wifi("connect", &json!({"ssid": "Home", "psk": "long\"enough"})).is_err());
        assert!(wifi("connect", &json!({"ssid": "Ho\nme", "psk": "longenough"})).is_err());
        assert!(wifi("connect", &json!({"ssid": "Home", "psk": "longenough", "key": "x"})).is_err());
        assert!(wifi("select", &json!({})).is_err());
        assert_eq!(wifi("connect", &json!({"ssid": "Home", "psk": "longenough"})).unwrap()["key"], "WPA2");
    }

    #[test]
    fn carries_operations_out() {
        let root = device("ops");
        let ui = Ui::new(&root);
        let call = |op: &str, args: Value| call(&root, &ui, op, &args);
        assert!(call("rm", json!({})).is_err());
        assert!(call("screen", json!({})).is_err());
        assert!(call("message", json!({"text": ""})).is_err() && call("message", json!({"text": "я".repeat(201)})).is_err());
        call("message", json!({"text": "я".repeat(200), "seconds": 9000})).unwrap();
        let sync = read_json(&root.run("ui-sync")).unwrap();
        assert_eq!(sync["cmds"][0]["seconds"], 600.0);
        assert!(std::path::Path::new(&root.run("wake")).exists());
        call("plug", json!({"on": true})).unwrap();
        assert_eq!(root.text("/run/open-cgs2/plug-cmd").as_deref(), Some("on"));
        assert!(call("plug", json!({"on": false})).is_err(), "the last command still waits");
        assert!(call("plug_pair", json!({"code": "12345 rm"})).is_err());
        assert!(call("logs", json!({"name": "../../etc/passwd"})).is_err());
    }

    #[test]
    fn logs_without_secrets() {
        let root = device("logs");
        std::fs::write(root.state("fetch.json"), r#"{"a": {"url": "https://a.example", "headers": {"Authorization": "Bearer abcdef123"}}}"#).unwrap();
        std::fs::write(root.state("panel.log"), "one\ntwo abcdef123\nthree\n").unwrap();
        assert_eq!(logs(&root, &json!({"name": "panel", "lines": 2})).unwrap()["text"], "two [secret]\nthree");
        assert_eq!(logs(&root, &json!({"name": "bt"})).unwrap()["text"], "");
    }

    #[test]
    fn reads_the_hourly_rows() {
        let root = device("history");
        std::fs::create_dir_all(root.state("hourly")).unwrap();
        std::fs::write(root.state("hourly/2025.csv"), "time,rows,temp\n100,60,21.5\n200,60,\n").unwrap();
        std::fs::write(root.state("hourly/2026.csv"), "time,rows,temp\n300,60,22\nbroken\n").unwrap();
        assert_eq!(history(&root, 200).unwrap(), json!({"columns": ["time", "rows", "temp"], "rows": [[200, 60, null], [300, 60, 22]]}));
    }
}
