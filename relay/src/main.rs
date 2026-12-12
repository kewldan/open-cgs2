//! The relay between a phone anywhere and a device at home, for the alarms' page: both call in over
//! HTTPS (a reverse proxy in front ends the TLS) and nothing is stored. The device (panel's
//! relay.rs) asks `POST /device` with the token of RELAY_TOKEN, `{"key": the key its QR code ends
//! in, "answer": {"id", "status", "body"} or null}`, and gets a phone's request, `{"id", "method",
//! "key", "body"}`, as soon as there is one, or `{}` after 25 s. A phone opens `/` and uses
//! `/api/alarms` with the key: 401 for a wrong one, 504 while the device is away. One device.
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use web::{error, same, Answer, Request};

/// An alarm list; a phone's command is far smaller, see MAX_COMMAND.
const MAX_BODY: usize = 64 * 1024;
const MAX_COMMAND: usize = 4 * 1024;
const MAX_CLIENTS: usize = 64;
const MAX_QUEUE: usize = 4;
const POLL: Duration = Duration::from_secs(25);
const ANSWER: Duration = Duration::from_secs(15);
/// How long the device may be gone between two rounds: it is carrying a command out.
const AWAY: Duration = Duration::from_secs(12);

#[derive(Default)]
struct State {
    key: String,
    /// The device's latest round, the only one that gets requests, and whether it still waits.
    round: u64,
    waiting: bool,
    seen: Option<Instant>,
    last_id: u64,
    queue: VecDeque<(u64, Value)>,
    /// Phones waiting, and the answers come for them.
    answers: HashMap<u64, Option<Answer>>,
}

struct Relay {
    token: String,
    state: Mutex<State>,
    changed: Condvar,
    poll: Duration,
    answer: Duration,
}

impl Relay {
    fn new(token: String, poll: Duration, answer: Duration) -> Relay {
        // Ids go on rising over a restart, so a late answer finds no one else's phone.
        let last_id = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        Relay { token, state: Mutex::new(State { last_id, ..State::default() }), changed: Condvar::new(), poll, answer }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn handle(&self, r: &Request) -> Answer {
        match (r.method.as_str(), r.path.as_str()) {
            ("GET", "/") => (200, web::HTML, web::PAGE.into()),
            ("POST", "/device") if same(&r.key, &self.token) => self.device(&r.body),
            ("POST", "/device") => error(401, "token"),
            ("GET" | "POST", "/api/alarms") => self.phone(r),
            _ => error(404, "not found"),
        }
    }

    fn device(&self, body: &[u8]) -> Answer {
        let v: Value = serde_json::from_slice(body).unwrap_or_default();
        let Some(key) = v["key"].as_str().filter(|k| k.len() >= 32) else { return error(400, "key") };
        let mut s = self.lock();
        s.key = key.into();
        s.round += 1;
        let round = s.round;
        s.waiting = true;
        let a = &v["answer"];
        if let (Some(id), Some(status), Some(text)) = (a["id"].as_u64(), a["status"].as_u64(), a["body"].as_str()) {
            if let Some(slot) = s.answers.get_mut(&id) {
                *slot = Some((status as u16, web::JSON, text.into()));
            }
        }
        self.changed.notify_all();
        let (mut s, _) = self
            .changed
            .wait_timeout_while(s, self.poll, |s| s.round == round && s.queue.is_empty())
            .unwrap_or_else(|e| e.into_inner());
        if s.round != round {
            return (200, web::JSON, "{}".into());
        }
        s.waiting = false;
        s.seen = Some(Instant::now());
        let next = s.queue.pop_front().map_or(json!({}), |(_, v)| v);
        (200, web::JSON, next.to_string())
    }

    fn phone(&self, r: &Request) -> Answer {
        let Some(body) = std::str::from_utf8(&r.body).ok().filter(|b| b.len() <= MAX_COMMAND) else { return error(400, "bad command") };
        let mut s = self.lock();
        if !s.waiting && !s.seen.is_some_and(|t| t.elapsed() < AWAY) {
            return error(504, "offline");
        }
        if !same(&r.key, &s.key) {
            return error(401, "key");
        }
        if s.queue.len() >= MAX_QUEUE {
            return error(503, "busy");
        }
        s.last_id += 1;
        let id = s.last_id;
        s.queue.push_back((id, json!({"id": id, "method": r.method, "key": r.key, "body": body})));
        s.answers.insert(id, None);
        self.changed.notify_all();
        let (mut s, _) = self
            .changed
            .wait_timeout_while(s, self.answer, |s| s.answers.get(&id).is_some_and(Option::is_none))
            .unwrap_or_else(|e| e.into_inner());
        s.queue.retain(|(i, _)| *i != id);
        s.answers.remove(&id).flatten().unwrap_or_else(|| error(504, "offline"))
    }
}

fn main() {
    let token = std::env::var("RELAY_TOKEN").unwrap_or_default();
    if token.len() < 32 {
        eprintln!("RELAY_TOKEN must be at least 32 characters");
        std::process::exit(1);
    }
    let listen = std::env::var("RELAY_LISTEN").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let listener = TcpListener::bind(&listen).unwrap_or_else(|e| {
        eprintln!("{listen}: {e}");
        std::process::exit(1);
    });
    let relay = Arc::new(Relay::new(token, POLL, ANSWER));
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
        let relay = relay.clone();
        thread::spawn(move || {
            web::serve(s, MAX_BODY, |r| relay.handle(r));
            CLIENTS.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "0123456789abcdef0123456789abcdef";

    fn request(method: &str, path: &str, key: &str, body: &str) -> Request {
        Request { method: method.into(), path: path.into(), key: key.into(), body: body.into() }
    }

    fn poll(r: &Relay, answer: Value) -> Value {
        let a = r.handle(&request("POST", "/device", "token", &json!({"key": KEY, "answer": answer}).to_string()));
        assert_eq!(a.0, 200);
        serde_json::from_str(&a.2).unwrap()
    }

    #[test]
    fn carries_a_request_and_its_answer() {
        let r = Arc::new(Relay::new("token".into(), Duration::from_secs(5), Duration::from_secs(5)));
        let device = {
            let r = r.clone();
            thread::spawn(move || {
                let q = poll(&r, Value::Null);
                assert_eq!((q["method"].as_str(), q["body"].as_str(), q["key"].as_str()), (Some("POST"), Some("{}"), Some(KEY)));
                poll(&r, json!({"id": q["id"], "status": 200, "body": "[1]"}))
            })
        };
        while !r.lock().waiting {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(r.handle(&request("POST", "/api/alarms", "wrong", "{}")).0, 401);
        let a = r.handle(&request("POST", "/api/alarms", KEY, "{}"));
        assert_eq!((a.0, a.2.as_str()), (200, "[1]"));
        // A newer round lets the older one go, empty-handed.
        while !r.lock().waiting {
            thread::sleep(Duration::from_millis(5));
        }
        let newer = {
            let r = r.clone();
            thread::spawn(move || poll(&r, Value::Null))
        };
        assert_eq!(device.join().unwrap(), json!({}));
        assert_eq!(r.handle(&request("GET", "/api/alarms", "wrong", "")).0, 401);
        r.lock().round += 1;
        r.changed.notify_all();
        newer.join().unwrap();
    }

    #[test]
    fn says_when_the_device_is_away() {
        let r = Relay::new("token".into(), Duration::from_millis(20), Duration::from_millis(20));
        assert_eq!(r.handle(&request("GET", "/api/alarms", KEY, "")).0, 504);
        assert_eq!(r.handle(&request("POST", "/device", "wrong", "{}")).0, 401);
        assert_eq!(poll(&r, Value::Null), json!({}));
        // Just seen, but it never comes back for the request.
        assert_eq!(r.handle(&request("GET", "/api/alarms", KEY, "")).0, 504);
        assert!(r.lock().queue.is_empty() && r.lock().answers.is_empty());
    }
}
