//! The alarms' page from outside the home network, through a relay (../../relay) on a server of the
//! user's: /userdata/open-cgs2/relay.json holds `{"url": "https://HOST/PATH/", "token": "…"}`, read
//! again each round. The device calls out and nothing reaches in: it asks the relay for a phone's
//! request, waits there until one comes or 25 s pass, and brings the answer along the next time.
//! The phone's key is checked here as well as by the relay.
use crate::{log, web_alarms};
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const FILE: &str = "/userdata/open-cgs2/relay.json";

pub struct Relay {
    /// Ends in a slash.
    pub url: String,
    token: String,
}

impl Relay {
    pub fn load() -> Option<Relay> {
        Relay::parse(&serde_json::from_str(&std::fs::read_to_string(FILE).ok()?).ok()?)
    }

    /// Only https: the key and the token go along.
    fn parse(v: &Value) -> Option<Relay> {
        let (url, token) = (v["url"].as_str()?, v["token"].as_str()?);
        (url.starts_with("https://") && !token.is_empty()).then(|| Relay { url: format!("{}/", url.trim_end_matches('/')), token: token.into() })
    }
}

/// A value in curl's config file.
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r"))
}

/// One round: hands `body` over and waits for a request. curl reads it all from stdin, which keeps
/// the secrets off its command line.
fn ask(r: &Relay, body: &Value) -> Result<Value, String> {
    let config = format!(
        "url = {}\nheader = {}\nheader = \"Content-Type: application/json\"\nheader = \"Expect:\"\ndata-raw = {}\n",
        quoted(&format!("{}device", r.url)),
        quoted(&format!("Authorization: Bearer {}", r.token)),
        quoted(&body.to_string())
    );
    let mut curl = Command::new("curl")
        .args(["-fsS", "--connect-timeout", "10", "--max-time", "40", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    // Dropped at the end of the statement, which ends curl's input.
    let sent = curl.stdin.take().map(|mut i| i.write_all(config.as_bytes()));
    let out = curl.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    if let Some(Err(e)) = sent {
        return Err(e.to_string());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
}

pub fn run(key: Arc<str>) {
    thread::spawn(move || {
        let mut answer = Value::Null;
        let mut wait = 5;
        let mut up = None;
        loop {
            let Some(r) = Relay::load() else {
                up = None;
                thread::sleep(Duration::from_secs(10));
                continue;
            };
            match ask(&r, &json!({"key": &*key, "answer": answer})) {
                Ok(v) => {
                    wait = 5;
                    if up != Some(true) {
                        log("relay: connected");
                    }
                    up = Some(true);
                    answer = Value::Null;
                    if v["id"].is_u64() {
                        let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
                        let q = web::Request { method: text("method"), path: "/api/alarms".into(), key: text("key"), body: text("body").into_bytes() };
                        let (status, _, body) = web_alarms::answer(&q, &key);
                        answer = json!({"id": v["id"], "status": status, "body": body});
                    }
                }
                Err(e) => {
                    if up != Some(false) {
                        log(format!("relay: {e}"));
                    }
                    up = Some(false);
                    thread::sleep(Duration::from_secs(wait));
                    wait = (wait * 2).min(60);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_https_relays_only() {
        let parse = |url: &str, token: &str| Relay::parse(&json!({"url": url, "token": token})).map(|r| r.url);
        assert_eq!(parse("https://example.com/cgs2", "t").as_deref(), Some("https://example.com/cgs2/"));
        assert!(parse("http://example.com/", "t").is_none() && parse("https://example.com/", "").is_none());
    }

    #[test]
    fn quotes_for_curl() {
        assert_eq!(quoted("{\"a\":\"\\n\"}\n"), r#""{\"a\":\"\\n\"}\n""#);
    }
}
