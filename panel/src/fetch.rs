//! Web requests the screen cannot make itself: QML's XMLHttpRequest will not send a Cookie or a
//! User-Agent, so a page that needs one names it in /userdata/open-cgs2/fetch.json and reads the
//! answer from /run/open-cgs2/fetch/NAME.json. The list is a JSON object of
//! `"NAME": {"url": "…", "headers": {"Authorization": "Bearer …"}, "every": SECONDS}`, read again
//! each round so edits apply without a restart; curl does the fetching. A failed fetch leaves the
//! last good answer in place.
use crate::{log, screen};
use serde_json::Value;
use std::collections::HashMap;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

const LIST: &str = "/userdata/open-cgs2/fetch.json";
const OUT: &str = "/run/open-cgs2/fetch";
const DEFAULT_EVERY: u64 = 300;
const MIN_EVERY: u64 = 15;
const DARK_EVERY: Duration = Duration::from_secs(900);

/// One request from the list.
#[derive(Debug, PartialEq)]
struct Request {
    name: String,
    url: String,
    headers: Vec<(String, String)>,
    every: Duration,
}

/// The requests in `list`, skipping any without a usable name or an http(s) URL.
fn parse(list: &Value) -> Vec<Request> {
    let Some(map) = list.as_object() else { return Vec::new() };
    map.iter()
        .filter(|(name, _)| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .filter_map(|(name, r)| {
            let url = r["url"].as_str()?;
            if !url.starts_with("https://") && !url.starts_with("http://") {
                return None;
            }
            let headers = r["headers"]
                .as_object()
                .map(|h| h.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect())
                .unwrap_or_default();
            let every = r["every"].as_u64().unwrap_or(DEFAULT_EVERY).max(MIN_EVERY);
            Some(Request { name: name.clone(), url: url.to_string(), headers, every: Duration::from_secs(every) })
        })
        .collect()
}

fn fetch(r: &Request) -> Result<Vec<u8>, String> {
    let mut cmd = Command::new("curl");
    cmd.args(["-fsSL", "--max-time", "20", "--compressed"]);
    for (k, v) in &r.headers {
        cmd.arg("-H").arg(format!("{k}: {v}"));
    }
    let out = cmd.arg(&r.url).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(out.stdout)
}

fn store(name: &str, body: &[u8]) -> std::io::Result<()> {
    let tmp = format!("{OUT}/.{name}.tmp");
    std::fs::write(&tmp, body)?;
    std::fs::rename(&tmp, format!("{OUT}/{name}.json"))
}

pub fn run() {
    thread::spawn(|| {
        let _ = std::fs::create_dir_all(OUT);
        let mut last: HashMap<String, Instant> = HashMap::new();
        let mut failing: HashMap<String, bool> = HashMap::new();
        loop {
            let list = std::fs::read_to_string(LIST).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
            for r in parse(&list) {
                // With the screen dark nobody reads them.
                let every = if screen::seen() { r.every } else { r.every.max(DARK_EVERY) };
                if last.get(&r.name).is_some_and(|t| t.elapsed() < every) {
                    continue;
                }
                last.insert(r.name.clone(), Instant::now());
                match fetch(&r).and_then(|body| store(&r.name, &body).map_err(|e| e.to_string())) {
                    Ok(()) => {
                        if failing.remove(&r.name).is_some() {
                            log(format!("fetch {}: back", r.name));
                        }
                    }
                    Err(e) => {
                        if failing.insert(r.name.clone(), true).is_none() {
                            log(format!("fetch {}: {e}", r.name));
                        }
                    }
                }
            }
            thread::sleep(Duration::from_secs(5));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_list() {
        let list = serde_json::json!({
            "remnawave": {"url": "https://panel.example/api/system/stats", "headers": {"Authorization": "Bearer x"}, "every": 60},
            "fast": {"url": "https://a.example/", "every": 1},
            "../escape": {"url": "https://a.example/"},
            "local": {"url": "file:///etc/shadow"}
        });
        let r = parse(&list);
        assert_eq!(r.len(), 2);
        let fast = r.iter().find(|r| r.name == "fast").unwrap();
        assert_eq!(fast.every, Duration::from_secs(MIN_EVERY));
        let rw = r.iter().find(|r| r.name == "remnawave").unwrap();
        assert_eq!(rw.headers, vec![("Authorization".to_string(), "Bearer x".to_string())]);
        assert_eq!(rw.every, Duration::from_secs(60));
    }
}
