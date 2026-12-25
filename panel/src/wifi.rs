//! Wi-Fi for the screen's Wi-Fi pages, through wpa_supplicant's wpa_cli: what the stock app's C++
//! did. The screen writes one JSON command at a time to /run/open-cgs2/wifi-cmd:
//! `{"op": "scan"}`, `{"op": "connect", "ssid": …, "psk": …, "key": "WPA2"}` (a new network; key
//! is NONE, WEP, WPA, WPA2 or WPA3), `{"op": "select", "ssid": …}` (a saved one), `{"op":
//! "forget", "ssid": …}` or `{"op": "enable", "on": bool}`, and reads /run/open-cgs2/wifi.json:
//! `{"state", "ssid", "ip", "rssi", "networks": [{"ssid", "rssi", "secure", "saved"}], "saved":
//! […], "busy": ssid being joined, "event": {"kind", "ssid", "n"}}`. `event.kind` is
//! "password", "timeout", "failed", "forgot" or "forget-failed", and `n` counts events so a repeat
//! is seen. The command file is removed once read: a password goes no further than wpa_cli.
use crate::{link, log, screen};
use serde_json::{json, Value};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

const CMD: &str = "/run/open-cgs2/wifi-cmd";
const OUT: &str = "/run/open-cgs2/wifi.json";
const IFACE: &str = "wlan0";
/// Between two looks at the connection, each a few programs run: while someone may see it, and not.
const LOOK: Duration = Duration::from_secs(10);
const REST: Duration = Duration::from_secs(60);
/// How long after a command the networks around are read with each look, and how often otherwise.
const LIST_FOR: Duration = Duration::from_secs(120);
const JOIN_TIMEOUT: Duration = Duration::from_secs(25);

fn cli(args: &[&str]) -> String {
    Command::new("wpa_cli")
        .arg("-i")
        .arg(IFACE)
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn ok(args: &[&str]) -> bool {
    cli(args).trim() == "OK"
}

/// `key=value` lines of `wpa_cli status`.
fn status() -> Vec<(String, String)> {
    cli(&["status"])
        .lines()
        .filter_map(|l| l.split_once('=').map(|(k, v)| (k.to_string(), v.to_string())))
        .collect()
}

fn get<'a>(s: &'a [(String, String)], k: &str) -> Option<&'a str> {
    s.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str())
}

/// Saved networks as (id, ssid).
fn saved() -> Vec<(String, String)> {
    cli(&["list_networks"])
        .lines()
        .skip(1)
        .filter_map(|l| {
            let mut f = l.split('\t');
            Some((f.next()?.to_string(), f.next()?.to_string()))
        })
        .collect()
}

/// Networks in range as (ssid, rssi, secure), the strongest of each name, strongest first.
fn parse_scan(text: &str) -> Vec<(String, i32, bool)> {
    let mut out: Vec<(String, i32, bool)> = Vec::new();
    for l in text.lines().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 5 || f[4].is_empty() || f[4].starts_with("\\x00") {
            continue;
        }
        let rssi: i32 = f[2].parse().unwrap_or(-100);
        let secure = ["WPA", "WEP", "SAE", "RSN"].iter().any(|k| f[3].contains(k));
        match out.iter_mut().find(|n| n.0 == f[4]) {
            Some(n) if n.1 < rssi => *n = (f[4].to_string(), rssi, secure),
            Some(_) => {}
            None => out.push((f[4].to_string(), rssi, secure)),
        }
    }
    out.sort_by_key(|n| std::cmp::Reverse(n.1));
    out
}

/// The signal of the network we are on, from its line in the scan, else from iw.
fn current_rssi(bssid: &str, scan: &str) -> Option<i32> {
    scan.lines().find(|l| l.starts_with(bssid)).and_then(|l| l.split('\t').nth(2)?.parse().ok()).or_else(|| {
        let link = Command::new("iw").args(["dev", IFACE, "link"]).output().ok()?;
        let text = String::from_utf8_lossy(&link.stdout).into_owned();
        let line = text.lines().find(|l| l.trim_start().starts_with("signal:"))?;
        line.split_whitespace().nth(1)?.parse().ok()
    })
}

/// wpa_cli wants a quoted string for an SSID or a passphrase; it takes them as they are, so a
/// quote in one would end it early: those go hex-encoded (an SSID) or are refused (a passphrase).
fn quoted(s: &str) -> String {
    format!("\"{s}\"")
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

struct Wifi {
    enabled: bool,
    busy: Option<String>,
    event: Value,
    events: u64,
    scan: String,
    saved: Vec<String>,
    written: String,
}

impl Wifi {
    fn event(&mut self, kind: &str, ssid: &str) {
        self.events += 1;
        self.event = json!({"kind": kind, "ssid": ssid, "n": self.events});
    }

    fn write(&mut self) {
        let st = status();
        let state = get(&st, "wpa_state").unwrap_or("INTERFACE_DISABLED").to_string();
        let ssid = get(&st, "ssid").unwrap_or("").to_string();
        let saved = &self.saved;
        let networks: Vec<Value> = parse_scan(&self.scan)
            .into_iter()
            .map(|(s, rssi, secure)| json!({"ssid": s, "rssi": rssi, "secure": secure, "saved": saved.contains(&s)}))
            .collect();
        let rssi = get(&st, "bssid").and_then(|b| current_rssi(b, &self.scan));
        let v = json!({
            "enabled": self.enabled,
            "state": state,
            "ssid": ssid,
            "ip": get(&st, "ip_address").unwrap_or(""),
            "rssi": rssi,
            "secure": get(&st, "key_mgmt").is_some_and(|k| k != "NONE"),
            "networks": networks,
            "saved": saved,
            "busy": self.busy,
            "event": self.event,
        });
        let text = v.to_string();
        if text == self.written {
            return;
        }
        let tmp = format!("{OUT}.tmp");
        if std::fs::write(&tmp, &text).and_then(|_| std::fs::rename(&tmp, OUT)).is_ok() {
            self.written = text;
        }
    }

    /// The networks around and those saved.
    fn list(&mut self) {
        self.scan = cli(&["scan_results"]);
        self.saved = saved().into_iter().map(|(_, s)| s).collect();
    }

    fn rescan(&mut self) {
        cli(&["scan"]);
        thread::sleep(Duration::from_secs(3));
        self.scan = cli(&["scan_results"]);
    }

    /// Joins network `id` and waits for an address; the other saved networks stay enabled to
    /// fall back to. Ok(()) or the event's kind.
    fn join(&mut self, id: &str, ssid: &str) -> Result<(), &'static str> {
        self.busy = Some(ssid.to_string());
        self.write();
        ok(&["select_network", id]);
        let start = Instant::now();
        let mut handshakes = 0;
        let result = loop {
            thread::sleep(Duration::from_secs(1));
            let st = status();
            let state = get(&st, "wpa_state").unwrap_or("");
            if state == "COMPLETED" && get(&st, "ssid") == Some(ssid) && get(&st, "ip_address").is_some() {
                break Ok(());
            }
            if state == "4WAY_HANDSHAKE" {
                handshakes += 1;
            }
            if start.elapsed() > JOIN_TIMEOUT {
                break Err(if handshakes > 0 { "password" } else { "timeout" });
            }
        };
        ok(&["enable_network", "all"]);
        self.busy = None;
        result
    }

    fn run(&mut self, cmd: &Value) {
        let ssid = cmd["ssid"].as_str().unwrap_or("").to_string();
        match cmd["op"].as_str().unwrap_or("") {
            "scan" => self.rescan(),
            "enable" => {
                self.enabled = cmd["on"].as_bool().unwrap_or(true);
                ok(&[if self.enabled { "reconnect" } else { "disconnect" }]);
                log(format!("wifi {}", if self.enabled { "on" } else { "off" }));
            }
            "select" => {
                let Some((id, _)) = saved().into_iter().find(|(_, s)| *s == ssid) else {
                    return self.event("failed", &ssid);
                };
                log(format!("wifi: joining saved {ssid}"));
                if let Err(kind) = self.join(&id, &ssid) {
                    log(format!("wifi: {ssid}: {kind}"));
                    self.event(kind, &ssid);
                }
            }
            "connect" => {
                let psk = cmd["psk"].as_str().unwrap_or("");
                let key = cmd["key"].as_str().unwrap_or("WPA2");
                if ssid.is_empty() || psk.contains('"') || psk.contains('\n') {
                    return self.event("failed", &ssid);
                }
                // A network of that name saved before goes: this is its new password.
                for (id, s) in saved() {
                    if s == ssid {
                        ok(&["remove_network", &id]);
                    }
                }
                let id = cli(&["add_network"]).trim().to_string();
                let name = if ssid.contains('"') { hex(&ssid) } else { quoted(&ssid) };
                let mut set = vec![ok(&["set_network", &id, "ssid", &name]), ok(&["set_network", &id, "scan_ssid", "1"])];
                match key {
                    "NONE" => set.push(ok(&["set_network", &id, "key_mgmt", "NONE"])),
                    "WEP" => {
                        set.push(ok(&["set_network", &id, "key_mgmt", "NONE"]));
                        set.push(ok(&["set_network", &id, "wep_key0", &quoted(psk)]));
                    }
                    "WPA3" => {
                        set.push(ok(&["set_network", &id, "key_mgmt", "SAE"]));
                        set.push(ok(&["set_network", &id, "ieee80211w", "2"]));
                        set.push(ok(&["set_network", &id, "sae_password", &quoted(psk)]));
                    }
                    _ if psk.is_empty() => set.push(ok(&["set_network", &id, "key_mgmt", "NONE"])),
                    _ => {
                        set.push(ok(&["set_network", &id, "key_mgmt", "WPA-PSK SAE"]));
                        set.push(ok(&["set_network", &id, "ieee80211w", "1"]));
                        set.push(ok(&["set_network", &id, "psk", &quoted(psk)]));
                    }
                }
                if id.parse::<u32>().is_err() || set.contains(&false) {
                    ok(&["remove_network", &id]);
                    return self.event("failed", &ssid);
                }
                log(format!("wifi: joining new {ssid}"));
                match self.join(&id, &ssid) {
                    Ok(()) => {
                        ok(&["save_config"]);
                    }
                    Err(kind) => {
                        log(format!("wifi: {ssid}: {kind}"));
                        ok(&["remove_network", &id]);
                        ok(&["reconnect"]);
                        self.event(kind, &ssid);
                    }
                }
            }
            "forget" => {
                let ids: Vec<String> = saved().into_iter().filter(|(_, s)| *s == ssid).map(|(id, _)| id).collect();
                if ids.is_empty() || !ids.iter().all(|id| ok(&["remove_network", id])) || !ok(&["save_config"]) {
                    return self.event("forget-failed", &ssid);
                }
                log(format!("wifi: forgot {ssid}"));
                self.event("forgot", &ssid);
            }
            _ => {}
        }
    }
}

pub fn run() {
    thread::spawn(|| {
        let mut wifi = Wifi { enabled: true, busy: None, event: Value::Null, events: 0, scan: String::new(), saved: Vec::new(), written: String::new() };
        // When the connection and the networks were last looked at, and the last command.
        let (mut last, mut listed, mut asked): (Option<Instant>, Option<Instant>, Option<Instant>) = (None, None, None);
        let past = |t: Option<Instant>, d: Duration| t.is_none_or(|t| t.elapsed() >= d);
        loop {
            if let Ok(text) = std::fs::read_to_string(CMD) {
                let _ = std::fs::remove_file(CMD);
                if let Ok(cmd) = serde_json::from_str::<Value>(&text) {
                    wifi.run(&cmd);
                }
                wifi.list();
                wifi.write();
                (last, listed, asked) = (Some(Instant::now()), Some(Instant::now()), Some(Instant::now()));
            } else if past(last, if screen::seen() || link::watched() { LOOK } else { REST }) {
                if past(listed, REST) || !past(asked, LIST_FOR) {
                    wifi.list();
                    listed = Some(Instant::now());
                }
                wifi.write();
                last = Some(Instant::now());
            }
            thread::sleep(Duration::from_millis(500));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_strongest_of_each_name() {
        let scan = "bssid / frequency / signal level / flags / ssid\n\
            52:ff:20:83:6f:77\t5260\t-48\t[WPA2-PSK+FT/PSK-CCMP][WPS][ESS]\tHome\n\
            52:ff:20:83:6f:78\t2412\t-60\t[WPA2-PSK-CCMP][ESS]\tHome\n\
            00:11:22:33:44:55\t2437\t-70\t[ESS]\tCafe\n\
            00:11:22:33:44:56\t2437\t-40\t[ESS]\t\n";
        assert_eq!(parse_scan(scan), vec![("Home".into(), -48, true), ("Cafe".into(), -70, false)]);
        assert_eq!(current_rssi("52:ff:20:83:6f:78", scan), Some(-60));
    }

    #[test]
    fn hex_encodes_an_ssid() {
        assert_eq!(hex("a\"b"), "612262");
    }
}
