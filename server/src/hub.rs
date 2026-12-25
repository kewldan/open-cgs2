//! The middle: the documents with their revisions, the device's connection and what it last said,
//! and the browsers told of every change. docs/panel.md has the rules.
use crate::db::{now_ms, Db, Doc};
use crate::docs::{self, Invalid};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, oneshot};

/// The device answers a call within 40 s.
const CALL: Duration = Duration::from_secs(45);
/// A connection lost and found again within this long is no event.
const BLIP: Duration = Duration::from_secs(45);
const STATE_KEYS: [&str; 7] = ["sensors", "screen", "wifi", "plug", "update", "system", "ringtones"];

const OPS: [&str; 19] = [
    "screen", "reboot", "poweroff", "restart_screen", "restart_sensors", "update_check", "test_sound", "stop_sound", "fireworks",
    "message", "wifi_scan", "wifi_connect", "wifi_select", "wifi_forget", "plug", "plug_pair", "plug_unpair", "logs", "history",
];
/// Operations not worth a line in the events.
const QUIET: [&str; 4] = ["logs", "history", "wifi_scan", "stop_sound"];

#[derive(Debug, PartialEq)]
pub enum CallError {
    Unknown,
    Away,
    Refused(String),
}

struct Link {
    id: u64,
    tx: mpsc::UnboundedSender<String>,
}

#[derive(Default)]
struct Inner {
    docs: BTreeMap<String, Doc>,
    state: Map<String, Value>,
    link: Option<Link>,
    /// When the device was last heard, ms.
    seen: Option<i64>,
    /// When `sensors` last came, ms.
    sensors_at: i64,
    /// Whether the last event said the device was there.
    said_online: bool,
    version: String,
    browsers: usize,
    last_id: u64,
    calls: HashMap<u64, (u64, oneshot::Sender<Result<Value, String>>)>,
}

pub struct Hub {
    pub db: Db,
    inner: Mutex<Inner>,
    out: broadcast::Sender<Arc<str>>,
}

fn device_json(s: &Inner) -> Value {
    json!({"online": s.link.is_some(), "seen": s.seen})
}

fn doc_json(name: &str, d: &Doc) -> Value {
    json!({"rev": d.rev, "synced": d.acked == d.rev, "error": d.error, "value": docs::mask(name, &d.value)})
}

/// One browser with the dashboard open, for as long as it lives.
pub struct Viewer(Arc<Hub>);

impl Drop for Viewer {
    fn drop(&mut self) {
        let mut s = self.0.lock();
        s.browsers -= 1;
        if s.browsers == 0 {
            send(&s, &json!({"type": "watch", "on": false}));
        }
    }
}

fn send(s: &Inner, v: &Value) {
    if let Some(l) = &s.link {
        let _ = l.tx.send(v.to_string());
    }
}

impl Hub {
    pub fn new(db: Db) -> rusqlite::Result<Hub> {
        let docs = db.docs()?;
        let state = db.meta("state")?.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let seen = db.meta("seen")?.and_then(|t| t.parse().ok());
        let inner = Inner { docs, state, seen, ..Inner::default() };
        Ok(Hub { db, inner: Mutex::new(inner), out: broadcast::channel(256).0 })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn tell(&self, v: Value) {
        let _ = self.out.send(v.to_string().into());
    }

    pub fn event(&self, kind: &str, name: &str, text: &str) {
        self.event_at(now_ms(), kind, name, text);
    }

    fn event_at(&self, at: i64, kind: &str, name: &str, text: &str) {
        match self.db.add_event(at, kind, name, text) {
            Ok(Some(e)) => self.tell(json!({"type": "event", "event": e})),
            Ok(None) => {}
            Err(e) => eprintln!("events: {e}"),
        }
    }

    /// Stores a document as it now is, and tells the browsers.
    fn store(&self, s: &mut Inner, name: &str, d: Doc) {
        if let Err(e) = self.db.save_doc(name, &d) {
            eprintln!("{name}: {e}");
        }
        self.tell(json!({"type": "doc", "name": name, "doc": doc_json(name, &d)}));
        s.docs.insert(name.into(), d);
    }

    // The browser's side.

    /// Everything there is now, and all that changes after it.
    pub fn watch(self: &Arc<Hub>) -> (Value, broadcast::Receiver<Arc<str>>, Viewer) {
        let mut s = self.lock();
        s.browsers += 1;
        if s.browsers == 1 {
            send(&s, &json!({"type": "watch", "on": true}));
        }
        let docs: Map<String, Value> = s.docs.iter().map(|(n, d)| (n.clone(), doc_json(n, d))).collect();
        let snapshot = json!({"type": "snapshot", "device": device_json(&s), "docs": docs, "state": s.state});
        // Subscribed under the lock, so nothing falls between the snapshot and the changes.
        let rx = self.out.subscribe();
        drop(s);
        (snapshot, rx, Viewer(self.clone()))
    }

    /// A document's new value from the browser; its revision.
    pub fn put(&self, name: &str, value: &Value) -> Result<i64, Invalid> {
        self.edit(name, |old| docs::accept(name, value, old))
    }

    /// Changes a document by what is stored in it.
    pub fn edit(&self, name: &str, change: impl FnOnce(&Value) -> Result<Value, Invalid>) -> Result<i64, Invalid> {
        let mut s = self.lock();
        let old = s.docs.get(name).cloned().unwrap_or(Doc { rev: 0, acked: 0, error: None, value: Value::Null });
        let value = change(&old.value)?;
        // A refused value is worth sending again as it is; one that is in place is not.
        if value == old.value && old.error.is_none() && old.rev > 0 {
            return Ok(old.rev);
        }
        let rev = old.rev + 1;
        send(&s, &json!({"type": "set", "name": name, "rev": rev, "value": value}));
        self.store(&mut s, name, Doc { rev, acked: old.acked, error: None, value });
        drop(s);
        self.event("panel", name, "");
        Ok(rev)
    }

    /// The stored value with its secrets, for the server's own use.
    pub fn value(&self, name: &str) -> Value {
        self.lock().docs.get(name).map_or(Value::Null, |d| d.value.clone())
    }

    pub async fn call(&self, op: &str, args: &Value) -> Result<Value, CallError> {
        if !OPS.contains(&op) {
            return Err(CallError::Unknown);
        }
        let (tx, rx) = oneshot::channel();
        let id = {
            let mut s = self.lock();
            let Some(link) = s.link.as_ref().map(|l| l.id) else { return Err(CallError::Away) };
            s.last_id += 1;
            let id = s.last_id;
            send(&s, &json!({"type": "call", "id": id, "op": op, "args": args}));
            s.calls.insert(id, (link, tx));
            id
        };
        let result = tokio::time::timeout(CALL, rx).await;
        self.lock().calls.remove(&id);
        let result = match result {
            Ok(Ok(Ok(v))) => Ok(v),
            Ok(Ok(Err(e))) => Err(CallError::Refused(e)),
            // The connection went, or no answer came.
            Ok(Err(_)) | Err(_) => Err(CallError::Away),
        };
        if !QUIET.contains(&op) {
            match &result {
                Ok(_) => self.event("call", op, ""),
                Err(CallError::Refused(e)) => self.event("error", op, e),
                Err(_) => self.event("error", op, "no answer from the device"),
            }
        }
        result
    }

    // The device's side.

    /// The device is here: its messages come through `heard`, those for it out of the receiver,
    /// which ends when a newer connection takes over.
    pub fn connect(&self) -> (u64, mpsc::UnboundedReceiver<String>) {
        let (tx, rx) = mpsc::unbounded_channel();
        let mut s = self.lock();
        s.last_id += 1;
        let id = s.last_id;
        s.link = Some(Link { id, tx });
        s.calls.retain(|_, (link, _)| *link == id);
        s.seen = Some(now_ms());
        send(&s, &json!({"type": "watch", "on": s.browsers > 0}));
        self.tell(json!({"type": "device", "device": device_json(&s)}));
        (id, rx)
    }

    pub fn disconnect(self: &Arc<Hub>, id: u64) {
        let mut s = self.lock();
        s.calls.retain(|_, (link, _)| *link != id);
        if s.link.as_ref().is_none_or(|l| l.id != id) {
            return;
        }
        s.link = None;
        let at = now_ms();
        s.seen = Some(at);
        self.tell(json!({"type": "device", "device": device_json(&s)}));
        drop(s);
        self.keep();
        let hub = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(BLIP).await;
            let mut s = hub.lock();
            if s.link.is_none() && s.seen == Some(at) && s.said_online {
                s.said_online = false;
                drop(s);
                hub.event_at(at, "offline", "", "");
            }
        });
    }

    /// Whether this connection is still the device's one.
    pub fn alive(&self, id: u64) {
        let mut s = self.lock();
        if s.link.as_ref().is_some_and(|l| l.id == id) {
            s.seen = Some(now_ms());
        }
    }

    /// A message of the device's. True for `hello`.
    pub fn heard(&self, id: u64, v: &Value) -> bool {
        let mut s = self.lock();
        if s.link.as_ref().is_none_or(|l| l.id != id) {
            return false;
        }
        s.seen = Some(now_ms());
        let name = v["name"].as_str().filter(|n| docs::NAMES.contains(n)).unwrap_or("");
        match v["type"].as_str().unwrap_or("") {
            "hello" => {
                for name in docs::NAMES {
                    let d = &v["docs"][name];
                    if !d.is_object() {
                        continue;
                    }
                    self.meet(&mut s, name, d["rev"].as_i64().unwrap_or(0), d["dirty"] == true, &d["value"]);
                }
                if !s.said_online {
                    s.said_online = true;
                    drop(s);
                    self.event("online", "", "");
                }
                return true;
            }
            "doc" if !name.is_empty() => {
                let known = s.docs.get(name);
                // One of ours is on its way there, and wins.
                if known.is_some_and(|d| d.acked != d.rev && d.error.is_none()) {
                    return false;
                }
                let rev = known.map_or(0, |d| d.rev);
                self.take(&mut s, name, rev, &v["value"]);
                drop(s);
                self.event("device", name, "");
            }
            "ack" => {
                let Some(mut d) = s.docs.get(name).cloned() else { return false };
                // An answer to an older revision: a newer one is on its way.
                if v["rev"].as_i64() != Some(d.rev) {
                    return false;
                }
                d.error = v["error"].as_str().map(String::from);
                if d.error.is_none() {
                    d.acked = d.rev;
                }
                let error = d.error.clone();
                self.store(&mut s, name, d);
                drop(s);
                if let Some(e) = error {
                    self.event("error", name, &e);
                }
            }
            "state" => {
                let mut changed = Map::new();
                let mut news = None;
                for k in STATE_KEYS {
                    let Some(v) = v.get(k) else { continue };
                    if k == "sensors" {
                        s.sensors_at = now_ms();
                    }
                    if s.state.get(k) == Some(v) {
                        continue;
                    }
                    if k == "update" {
                        let (was, is) = (s.state.get(k).map_or(&Value::Null, |u| &u["state"]), &v["state"]);
                        // Not on the first word after a start: that is old news.
                        if was != is && s.state.contains_key(k) && (is == "done" || is == "failed") {
                            news = Some((is.as_str().unwrap_or("").to_string(), v["version"].as_str().unwrap_or("").to_string()));
                        }
                    }
                    s.state.insert(k.into(), v.clone());
                    changed.insert(k.into(), v.clone());
                }
                if let Some(v) = v["system"]["version"].as_str() {
                    s.version = v.into();
                }
                if !changed.is_empty() {
                    self.tell(json!({"type": "state", "state": changed}));
                }
                drop(s);
                if let Some((state, version)) = news {
                    self.event("update", &state, &version);
                }
            }
            "result" => {
                if let Some((_, tx)) = v["id"].as_u64().and_then(|id| s.calls.remove(&id)) {
                    let _ = tx.send(if v["ok"] == true {
                        Ok(v["value"].clone())
                    } else {
                        Err(v["error"].as_str().unwrap_or("failed").chars().take(500).collect())
                    });
                }
            }
            _ => {}
        }
        false
    }

    /// The device's value becomes ours, one revision on from the later of the two.
    fn take(&self, s: &mut Inner, name: &str, rev: i64, value: &Value) {
        let rev = s.docs.get(name).map_or(0, |d| d.rev).max(rev) + 1;
        send(s, &json!({"type": "synced", "name": name, "rev": rev}));
        self.store(s, name, Doc { rev, acked: rev, error: None, value: value.clone() });
    }

    /// Settles a document in the device's `hello`.
    fn meet(&self, s: &mut Inner, name: &str, rev: i64, dirty: bool, value: &Value) {
        match s.docs.get(name).cloned() {
            None => self.take(s, name, rev, value),
            Some(d) if d.rev == rev && dirty => self.take(s, name, rev, value),
            Some(d) if d.rev != rev => send(s, &json!({"type": "set", "name": name, "rev": d.rev, "value": d.value})),
            Some(mut d) => {
                if d.acked != rev || d.error.is_some() {
                    d.acked = rev;
                    d.error = None;
                    self.store(s, name, d);
                }
            }
        }
    }

    /// The minute's readings into the history, when they are fresh.
    pub fn sample(&self) {
        let now = now_ms();
        let sensors = {
            let s = self.lock();
            (s.link.is_some() && now - s.sensors_at < 90_000).then(|| s.state.get("sensors").cloned()).flatten()
        };
        if let Some(v) = sensors {
            if let Err(e) = self.db.add_sample(now / 1000, &v) {
                eprintln!("history: {e}");
            }
        }
        self.keep();
    }

    /// What the device last said, for after a restart of the server.
    pub fn keep(&self) {
        let (state, seen) = {
            let s = self.lock();
            (Value::Object(s.state.clone()).to_string(), s.seen)
        };
        let r = self.db.set_meta("state", &state).and_then(|_| seen.map_or(Ok(()), |t| self.db.set_meta("seen", &t.to_string())));
        if let Err(e) = r {
            eprintln!("state: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hub() -> Arc<Hub> {
        Arc::new(Hub::new(Db::open(":memory:").unwrap()).unwrap())
    }

    fn next(rx: &mut mpsc::UnboundedReceiver<String>) -> Value {
        rx.try_recv().map_or(Value::Null, |t| serde_json::from_str(&t).unwrap())
    }

    fn hello(name: &str, rev: i64, dirty: bool, value: Value) -> Value {
        json!({"type": "hello", "docs": {name: {"rev": rev, "dirty": dirty, "value": value}}})
    }

    #[tokio::test]
    async fn settles_documents_on_hello() {
        let h = hub();
        let (id, mut rx) = h.connect();
        assert_eq!(next(&mut rx), json!({"type": "watch", "on": false}));
        // Unknown here: the device's, past the revision it had with an earlier server.
        assert!(h.heard(id, &hello("sound", 7, false, json!({"alarm": 40}))));
        assert_eq!(next(&mut rx), json!({"type": "synced", "name": "sound", "rev": 8}));
        assert_eq!(h.value("sound")["alarm"], 40);
        // Changed there while apart.
        h.heard(id, &hello("sound", 8, true, json!({"alarm": 50})));
        assert_eq!(next(&mut rx)["rev"], 9);
        // Changed here, and there as well: ours wins.
        assert_eq!(h.put("sound", &json!({"alarm": 60})).unwrap(), 10);
        assert_eq!(next(&mut rx)["value"], json!({"alarm": 60}));
        h.heard(id, &hello("sound", 9, true, json!({"alarm": 70})));
        assert_eq!(next(&mut rx), json!({"type": "set", "name": "sound", "rev": 10, "value": {"alarm": 60}}));
        // Applied, but its ack was lost.
        h.heard(id, &hello("sound", 10, false, json!({"alarm": 60})));
        assert_eq!(next(&mut rx), Value::Null);
        assert_eq!(h.lock().docs["sound"].acked, 10);
    }

    #[tokio::test]
    async fn a_set_on_its_way_beats_a_change_on_the_device() {
        let h = hub();
        let (id, mut rx) = h.connect();
        h.heard(id, &hello("sound", 0, false, json!({"alarm": 40})));
        h.put("sound", &json!({"alarm": 60})).unwrap();
        h.heard(id, &json!({"type": "doc", "name": "sound", "value": {"alarm": 10}}));
        assert_eq!(h.value("sound")["alarm"], 60);
        h.heard(id, &json!({"type": "ack", "name": "sound", "rev": 2, "error": "no room"}));
        assert_eq!(h.lock().docs["sound"].error.as_deref(), Some("no room"));
        // Refused, it no longer stands in the way.
        h.heard(id, &json!({"type": "doc", "name": "sound", "value": {"alarm": 10}}));
        assert_eq!((h.value("sound")["alarm"].clone(), h.lock().docs["sound"].rev), (json!(10), 3));
        while next(&mut rx) != Value::Null {}
    }

    #[tokio::test]
    async fn calls_are_answered_or_the_device_is_away() {
        let h = hub();
        assert_eq!(h.call("reboot", &json!({})).await, Err(CallError::Away));
        assert_eq!(h.call("rm", &json!({})).await, Err(CallError::Unknown));
        let (id, mut rx) = h.connect();
        next(&mut rx);
        let call = tokio::spawn({
            let h = h.clone();
            async move { h.call("plug", &json!({"on": true})).await }
        });
        let q: Value = serde_json::from_str(&rx.recv().await.unwrap()).unwrap();
        assert_eq!((&q["op"], &q["args"]), (&json!("plug"), &json!({"on": true})));
        h.heard(id, &json!({"type": "result", "id": q["id"], "ok": false, "error": "no plug"}));
        assert_eq!(call.await.unwrap(), Err(CallError::Refused("no plug".into())));
        let call = tokio::spawn({
            let h = h.clone();
            async move { h.call("reboot", &json!({})).await }
        });
        rx.recv().await.unwrap();
        // A newer connection takes over: the old one's messages count no more, nor its calls.
        let (newer, _rx) = h.connect();
        assert_eq!(call.await.unwrap(), Err(CallError::Away));
        assert!(rx.recv().await.is_none());
        h.heard(id, &json!({"type": "state", "screen": {"on": true}}));
        assert!(h.lock().state.is_empty());
        h.heard(newer, &json!({"type": "state", "screen": {"on": true}, "token": "x"}));
        assert_eq!(h.lock().state.len(), 1);
    }

    #[tokio::test]
    async fn browsers_never_see_secrets_and_wake_the_device() {
        let h = hub();
        h.put("github", &json!({"user": "u", "token": "ghp_secret"})).unwrap();
        let (_, mut rx) = h.connect();
        next(&mut rx);
        let (snapshot, mut changes, viewer) = h.watch();
        assert_eq!(next(&mut rx), json!({"type": "watch", "on": true}));
        h.put("github", &json!({"user": "v", "token": {"$secret": "/token"}})).unwrap();
        assert_eq!(next(&mut rx)["value"], json!({"user": "v", "token": "ghp_secret"}));
        let mut all = snapshot.to_string();
        while let Ok(t) = changes.try_recv() {
            all += &t;
        }
        assert!(all.contains("$secret") && !all.contains("ghp_secret"));
        drop(viewer);
        assert_eq!(next(&mut rx), json!({"type": "watch", "on": false}));
    }
}
