//! The device's end of the control panel (docs/panel.md): /userdata/open-cgs2/server.json, read
//! again every few seconds, holds `{"url": "https://HOST[/PATH]", "token": "…"}`, and a WebSocket
//! goes out to that server. Every setting is kept the same on both ends, the readings go up, and
//! what the dashboard asks for is done.
//!
//! One thread owns the socket. Settings are applied in order on another, as the screen takes a
//! second to answer, and each operation runs on its own.
mod docs;
mod ops;
mod state;
pub mod ui;

use crate::log;
use crate::root::{persist, read_json, Root};
pub use docs::minutes;
use docs::NAMES;
use serde_json::{json, Map, Value};
use state::Telemetry;
use std::collections::{HashMap, VecDeque};
use std::io::ErrorKind;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};
use tungstenite::client::IntoClientRequest;
use tungstenite::protocol::WebSocketConfig;
use tungstenite::{Error, HandshakeError, Message, WebSocket};
use ui::Ui;

const SILENCE: Duration = Duration::from_secs(60);
const TIMEOUT: Duration = Duration::from_secs(10);
/// How long a read waits before the rest of the loop has its turn.
const TURN: Duration = Duration::from_millis(250);
const ROUND: Duration = Duration::from_secs(1);
const MAX_WAIT: u64 = 60;
const MAX_CALLS: usize = 8;
const MAX_MESSAGE: usize = 4 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    /// Without a slash at the end.
    pub url: String,
    token: String,
}

impl Server {
    pub fn load(root: &Root) -> Option<Server> {
        Server::parse(&read_json(&root.state("server.json"))?)
    }

    /// Only https, as the token and the settings' secrets go along; http to this machine, to try it.
    fn parse(v: &Value) -> Option<Server> {
        let (url, token) = (v["url"].as_str()?.trim_end_matches('/'), v["token"].as_str()?);
        let host = |rest: &str| rest.split(['/', ':']).next().unwrap_or("").to_string();
        let good = match url.split_once("://")? {
            ("https", rest) => !host(rest).is_empty(),
            ("http", rest) => ["localhost", "127.0.0.1"].contains(&host(rest).as_str()),
            _ => false,
        };
        let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_graphic());
        (good && plain(url) && plain(token) && !url.contains(['@', '#', '?'])).then(|| Server { url: url.into(), token: token.into() })
    }

    /// Whether it is TLS, `host:port`, and the WebSocket's address.
    fn address(&self) -> (bool, String, String) {
        let (scheme, rest) = self.url.split_once("://").unwrap_or(("https", &self.url));
        let tls = scheme == "https";
        let host = rest.split('/').next().unwrap_or(rest);
        let addr = if host.contains(':') { host.into() } else { format!("{host}:{}", if tls { 443 } else { 80 }) };
        (tls, addr, format!("{}://{rest}/api/device/ws", if tls { "wss" } else { "ws" }))
    }

    fn connect(&self) -> Result<WebSocket<tls::Stream>, String> {
        let (tls, addr, url) = self.address();
        let mut request = url.into_client_request().map_err(|e| e.to_string())?;
        let token = format!("Bearer {}", self.token).parse().map_err(|_| "the token is not valid")?;
        request.headers_mut().insert("Authorization", token);
        let stream = tls::connect(&addr, tls, None, TIMEOUT).map_err(|e| format!("{addr}: {e}"))?;
        let config = WebSocketConfig::default().max_message_size(Some(MAX_MESSAGE)).max_frame_size(Some(MAX_MESSAGE));
        let (ws, _) = tungstenite::client::client_with_config(request, stream, Some(config)).map_err(|e| match e {
            HandshakeError::Failure(Error::Http(r)) => format!("{addr} answered {}", r.status()),
            HandshakeError::Failure(e) => format!("{addr}: {e}"),
            HandshakeError::Interrupted(_) => format!("{addr}: no answer"),
        })?;
        ws.get_ref().tcp().set_read_timeout(Some(TURN)).map_err(|e| e.to_string())?;
        Ok(ws)
    }
}

/// FNV-1a over the document's text; serde_json's maps are sorted, so equal documents have one text.
fn hash(v: &Value) -> u64 {
    v.to_string().bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

type Stamp = Vec<Option<(SystemTime, u64)>>;

/// A document and how it stands with the server.
struct Doc {
    name: &'static str,
    /// Its files when last read.
    stamp: Option<Stamp>,
    value: Value,
    hash: u64,
    /// The revision the device has, and the hash of what that is; None before the first.
    rev: u64,
    base: Option<u64>,
    /// Hashes of the values the server has been sent and has not called `synced` yet.
    sent: VecDeque<u64>,
    /// Whether the first of them went with the hello, which a `set` may answer instead.
    offered: bool,
    /// Documents from the server on their way into the files.
    applying: usize,
}

impl Doc {
    fn new(root: &Root, name: &'static str, kept: &Value) -> Doc {
        let mut d = Doc {
            name,
            stamp: None,
            value: docs::clean(name, &Value::Null).0,
            hash: 0,
            rev: kept["rev"].as_u64().unwrap_or(0),
            base: kept["hash"].as_str().and_then(|h| u64::from_str_radix(h, 16).ok()),
            sent: VecDeque::new(),
            offered: false,
            applying: 0,
        };
        d.hash = hash(&d.value);
        d.look(root);
        d
    }

    /// Reads the files again if they have changed.
    fn look(&mut self, root: &Root) {
        let stamp: Stamp =
            docs::files(root, self.name).iter().map(|f| std::fs::metadata(f).ok().and_then(|m| Some((m.modified().ok()?, m.len())))).collect();
        if self.stamp.as_ref() == Some(&stamp) {
            return;
        }
        if let Some(v) = docs::read(root, self.name) {
            self.hash = hash(&v);
            self.value = v;
            self.stamp = Some(stamp);
        }
    }

    fn dirty(&self) -> bool {
        self.base.is_some_and(|b| b != self.hash)
    }

    /// Whether the server has yet to hear of the value here.
    fn news(&self) -> bool {
        self.applying == 0 && self.sent.back().copied().or(self.base) != Some(self.hash)
    }

    /// What goes with the hello: the server answers for a value it has not had.
    fn offer(&mut self) {
        self.sent.clear();
        self.offered = self.base != Some(self.hash);
        if self.offered {
            self.sent.push_back(self.hash);
        }
    }

    /// The server sent its own value.
    fn refused(&mut self) {
        if std::mem::take(&mut self.offered) {
            self.sent.pop_front();
        }
        self.applying += 1;
    }

    /// The server took the oldest value sent as `rev`.
    fn synced(&mut self, rev: u64) {
        self.offered = false;
        self.rev = rev;
        self.base = Some(self.sent.pop_front().unwrap_or(self.hash));
    }

    /// The server's value, as cleaned, is in the files as `rev`.
    fn applied(&mut self, rev: u64, hash: u64) {
        self.rev = rev;
        self.base = Some(hash);
        self.stamp = None;
    }
}

struct Docs {
    root: Root,
    server: String,
    all: Vec<Doc>,
    kept: String,
}

impl Docs {
    /// With what link.json keeps, unless that was with another server.
    fn load(root: &Root, server: &Server) -> Docs {
        let kept = read_json(&root.state("link.json")).filter(|k| k["server"] == server.url.as_str()).unwrap_or_default();
        let all = NAMES.iter().map(|n| Doc::new(root, n, &kept["docs"][*n])).collect();
        Docs { root: root.clone(), server: server.url.clone(), all, kept: String::new() }
    }

    fn get(&mut self, name: &str) -> Option<&mut Doc> {
        self.all.iter_mut().find(|d| d.name == name)
    }

    fn save(&mut self) {
        let docs: Map<String, Value> = self
            .all
            .iter()
            .filter_map(|d| Some((d.name.to_string(), json!({"rev": d.rev, "hash": format!("{:016x}", d.base?)}))))
            .collect();
        let text = json!({"server": self.server, "docs": docs}).to_string();
        if text != self.kept {
            match persist(&self.root.state("link.json"), text.as_bytes(), 0o600) {
                Ok(()) => self.kept = text,
                Err(e) => log(format!("link.json: {e}")),
            }
        }
    }

    fn hello(&mut self) -> Value {
        let mut out = Map::new();
        for d in &mut self.all {
            d.look(&self.root);
            d.offer();
            out.insert(d.name.into(), json!({"rev": d.rev, "dirty": d.dirty(), "value": d.value}));
        }
        json!({"type": "hello", "proto": 1, "docs": out})
    }
}

/// From the threads that work for the socket's.
enum Back {
    /// A document's revision, the hash of its cleaned value, and how applying it went.
    Applied(String, u64, u64, Result<(), String>),
    Result(Value),
}

type Set = (String, u64, Value);

/// Applies the server's documents, one after the other.
fn applier(root: Root, ui: Ui, sets: Receiver<Set>, back: Sender<Back>) {
    for (name, rev, raw) in sets {
        let (value, error) = docs::clean(&name, &raw);
        let done = match error {
            Some(e) => Err(e),
            None => docs::apply(&root, &ui, &name, &value),
        };
        match &done {
            Ok(_) => log(format!("link: {name} set")),
            Err(e) => log(format!("link: {name}: {e}")),
        }
        let zone = done == Ok(true);
        if back.send(Back::Applied(name, rev, hash(&value), done.map(|_| ()))).is_err() {
            // The connection is gone; the server sends it again on the next one.
        }
        if zone {
            // Every program keeps the zone it started with. The supervisor starts all three again.
            let root = root.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_secs(3));
                root.system(&["killall", "qmlscene", "sensord"]);
                root.system(&["killall", "panel"]);
            });
        }
    }
}

struct Session<'a> {
    ws: WebSocket<tls::Stream>,
    root: &'a Root,
    ui: &'a Ui,
    docs: &'a mut Docs,
    sets: Sender<Set>,
    back: Sender<Back>,
    calls: Arc<AtomicUsize>,
    watched: bool,
}

impl Session<'_> {
    fn send(&mut self, v: Value) -> Result<(), String> {
        self.ws.send(Message::text(v.to_string())).map_err(|e| e.to_string())
    }

    fn take(&mut self, text: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let name = v["name"].as_str().unwrap_or("");
        match v["type"].as_str().unwrap_or("") {
            "watch" => {
                self.watched = v["on"] == true;
                set_watched(self.root, self.watched);
            }
            "synced" => {
                if let (Some(d), Some(rev)) = (self.docs.get(name), v["rev"].as_u64()) {
                    d.synced(rev);
                    self.docs.save();
                }
            }
            "set" => {
                let rev = v["rev"].as_u64().unwrap_or(0);
                match self.docs.get(name) {
                    Some(d) => {
                        d.refused();
                        self.sets.send((name.into(), rev, v["value"].clone())).map_err(|e| e.to_string())?;
                    }
                    None => self.send(json!({"type": "ack", "name": name, "rev": rev, "error": "no such document"}))?,
                }
            }
            "call" => {
                let (id, op, args) = (v["id"].clone(), v["op"].as_str().unwrap_or("").to_string(), v["args"].clone());
                if self.calls.fetch_add(1, Ordering::SeqCst) >= MAX_CALLS {
                    self.calls.fetch_sub(1, Ordering::SeqCst);
                    return self.send(json!({"type": "result", "id": id, "ok": false, "error": "too much at once"}));
                }
                let (root, ui, back, calls) = (self.root.clone(), self.ui.clone(), self.back.clone(), self.calls.clone());
                thread::spawn(move || {
                    let answer = match ops::call(&root, &ui, &op, &args) {
                        Ok(value) => json!({"type": "result", "id": id, "ok": true, "value": value}),
                        Err(e) => json!({"type": "result", "id": id, "ok": false, "error": e}),
                    };
                    calls.fetch_sub(1, Ordering::SeqCst);
                    let _ = back.send(Back::Result(answer));
                });
            }
            // Whatever a newer server may add.
            _ => {}
        }
        Ok(())
    }

    fn bring(&mut self, b: Back) -> Result<(), String> {
        match b {
            Back::Result(v) => self.send(v),
            Back::Applied(name, rev, hash, done) => {
                if let Some(d) = self.docs.get(&name) {
                    d.applying = d.applying.saturating_sub(1);
                    if done.is_ok() {
                        d.applied(rev, hash);
                    }
                }
                self.docs.save();
                self.send(match done {
                    Ok(()) => json!({"type": "ack", "name": name, "rev": rev}),
                    Err(e) => json!({"type": "ack", "name": name, "rev": rev, "error": e}),
                })
            }
        }
    }

    /// Every second: what has changed here since the last look.
    fn round(&mut self, telemetry: &mut Telemetry) -> Result<(), String> {
        let mut news = Vec::new();
        for d in &mut self.docs.all {
            if d.applying > 0 {
                continue;
            }
            d.look(self.root);
            if d.news() {
                d.sent.push_back(d.hash);
                news.push(json!({"type": "doc", "name": d.name, "value": d.value}));
            }
        }
        for n in news {
            self.send(n)?;
        }
        if let Some(mut s) = telemetry.due(self.root, self.watched) {
            s.insert("type".into(), json!("state"));
            self.send(Value::Object(s))?;
        }
        Ok(())
    }
}

/// One connection, until it ends; why it did.
fn session(root: &Root, ui: &Ui, server: &Server, docs: &mut Docs, connected: &mut bool) -> String {
    let ws = match server.connect() {
        Ok(ws) => ws,
        Err(e) => return e,
    };
    *connected = true;
    log(format!("link: connected to {}", server.url));
    let (back, results) = channel();
    let (sets, todo) = channel();
    for d in &mut docs.all {
        d.applying = 0;
    }
    {
        let (root, ui, back) = (root.clone(), ui.clone(), back.clone());
        thread::spawn(move || applier(root, ui, todo, back));
    }
    let mut s = Session { ws, root, ui, docs, sets, back, calls: Arc::default(), watched: false };
    let mut run = || -> Result<(), String> {
        let hello = s.docs.hello();
        s.send(hello)?;
        let (mut heard, mut next, mut checked) = (Instant::now(), Instant::now() + ROUND, Instant::now());
        let mut telemetry = Telemetry::default();
        loop {
            match s.ws.read() {
                Ok(m) => {
                    heard = Instant::now();
                    match m {
                        Message::Text(t) => s.take(&t)?,
                        Message::Close(_) => return Err("the server closed the connection".into()),
                        // The answer to a ping goes out with the flush.
                        _ => s.ws.flush().map_err(|e| e.to_string())?,
                    }
                }
                Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {}
                Err(e) => return Err(e.to_string()),
            }
            while let Ok(b) = results.try_recv() {
                s.bring(b)?;
            }
            if Instant::now() >= next {
                next = Instant::now() + ROUND;
                s.round(&mut telemetry)?;
            }
            if heard.elapsed() > SILENCE {
                return Err("the server went silent".into());
            }
            if checked.elapsed() > Duration::from_secs(10) {
                checked = Instant::now();
                if Server::load(root).as_ref() != Some(server) {
                    let _ = s.ws.close(None);
                    return Err("server.json changed".into());
                }
            }
        }
    };
    run().unwrap_err()
}

/// Whether someone has the dashboard open. `plug`, a program of its own, sees /run/open-cgs2/watched.
static WATCHED: AtomicBool = AtomicBool::new(false);

pub fn watched() -> bool {
    WATCHED.load(Ordering::Relaxed)
}

fn set_watched(root: &Root, on: bool) {
    WATCHED.store(on, Ordering::Relaxed);
    let path = root.run("watched");
    let _ = if on { std::fs::write(path, "") } else { std::fs::remove_file(path) };
}

/// Keeps the connection for good.
pub fn run(root: Root, ui: Ui) {
    set_watched(&root, false);
    let mut docs: HashMap<String, Docs> = HashMap::new();
    let mut wait = 1;
    let mut said = String::new();
    loop {
        let Some(server) = Server::load(&root) else {
            thread::sleep(Duration::from_secs(5));
            continue;
        };
        docs.retain(|url, _| *url == server.url);
        let d = docs.entry(server.url.clone()).or_insert_with(|| Docs::load(&root, &server));
        let (start, mut connected) = (Instant::now(), false);
        let why = session(&root, &ui, &server, d, &mut connected);
        set_watched(&root, false);
        if connected || why != said {
            log(format!("link: {why}"));
            said = why;
        }
        // A connection that lasted starts over; one that is refused or drops at once waits longer.
        if connected && start.elapsed() > Duration::from_secs(30) {
            wait = 1;
        }
        thread::sleep(Duration::from_secs(wait));
        wait = (wait * 2).min(MAX_WAIT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device's files in a directory of the test's own.
    pub fn device(name: &str) -> Root {
        let dir = std::env::temp_dir().join(format!("panel-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = Root::new(dir.to_str().unwrap());
        for d in ["/userdata/open-cgs2", "/run/open-cgs2", "/etc"] {
            std::fs::create_dir_all(root.path(d)).unwrap();
        }
        root
    }

    #[test]
    fn takes_https_and_this_machine() {
        let parse = |url: &str| Server::parse(&json!({"url": url, "token": "t"}));
        assert_eq!(parse("https://a.example/cgs2/").unwrap().address(), (true, "a.example:443".into(), "wss://a.example/cgs2/api/device/ws".into()));
        assert_eq!(parse("http://localhost:8080").unwrap().address(), (false, "localhost:8080".into(), "ws://localhost:8080/api/device/ws".into()));
        for bad in ["http://a.example", "http://localhost.example", "http://127.0.0.1@a.example", "https://", "ftp://a", "a.example"] {
            assert!(parse(bad).is_none(), "{bad}");
        }
        assert!(Server::parse(&json!({"url": "https://a.example", "token": ""})).is_none());
    }

    #[test]
    fn knows_what_changed_here() {
        let root = device("dirty");
        std::fs::write(root.state("sound.json"), r#"{"alarm": 50}"#).unwrap();
        let mut d = Doc::new(&root, "sound", &Value::Null);
        assert!(!d.dirty() && d.rev == 0 && d.value["alarm"] == 50);
        d.synced(3);
        assert!(!d.dirty() && !d.news());
        std::fs::write(root.state("sound.json"), r#"{"alarm": 100}"#).unwrap();
        d.look(&root);
        assert!(d.dirty() && d.news());
        // Sent once, and a change while it is on its way is news again.
        d.sent.push_back(d.hash);
        assert!(!d.news() && d.dirty());
        std::fs::write(root.state("sound.json"), r#"{"alarm": 7}"#).unwrap();
        d.look(&root);
        assert!(d.news());
        d.sent.push_back(d.hash);
        d.synced(4);
        assert!(d.dirty() && !d.news());
        d.synced(5);
        assert!(!d.dirty() && !d.news() && d.rev == 5);
    }

    #[test]
    fn the_hello_is_answered_by_either() {
        let root = device("offer");
        let mut d = Doc::new(&root, "sound", &Value::Null);
        d.offer();
        // On its way with the hello, so not sent again.
        assert!(!d.news());
        std::fs::write(root.state("sound.json"), r#"{"alarm": 7}"#).unwrap();
        d.look(&root);
        assert!(d.news());
        d.sent.push_back(d.hash);
        // The server had one of its own; the change after the hello is still answered.
        d.refused();
        assert_eq!(d.sent.len(), 1);
        d.synced(4);
        assert!(!d.dirty());
        // Nothing new: nothing offered, and no answer comes.
        d.offer();
        assert!(d.sent.is_empty() && !d.offered);
    }

    #[test]
    fn the_same_document_has_one_hash() {
        let a = docs::clean("sound", &json!({"alarm": 50.0, "alert": 60})).0;
        let b = docs::clean("sound", &json!({"alert": 60, "alarm": 50})).0;
        assert_eq!(hash(&a), hash(&b));
    }

    #[test]
    fn keeps_revisions_for_one_server() {
        let root = device("kept");
        let server = |url: &str| Server { url: url.into(), token: "t".into() };
        let mut d = Docs::load(&root, &server("https://a"));
        d.get("ui").unwrap().synced(9);
        d.save();
        assert_eq!(Docs::load(&root, &server("https://a")).get("ui").unwrap().rev, 9);
        assert!(!Docs::load(&root, &server("https://a")).get("ui").unwrap().dirty());
        assert_eq!(Docs::load(&root, &server("https://b")).get("ui").unwrap().rev, 0);
    }

    /// A whole connection, with a server that takes, sets and asks.
    #[test]
    fn talks_to_a_server() {
        let root = device("session");
        std::fs::write(root.state("location.json"), r#"{"city": "Tokyo", "latitude": 35.7, "longitude": 139.7}"#).unwrap();
        std::fs::write(root.run("sensors"), r#"{"co2": 600}"#).unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}/cgs2", listener.local_addr().unwrap().port());
        std::fs::write(root.state("server.json"), json!({"url": url, "token": "secret"}).to_string()).unwrap();
        let device = root.clone();
        thread::spawn(move || run(device.clone(), Ui::new(&device)));
        let (tcp, _) = listener.accept().unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        #[allow(clippy::result_large_err)]
        let mut ws = tungstenite::accept_hdr(tcp, |r: &tungstenite::handshake::server::Request, a| {
            assert_eq!((r.uri().path(), r.headers()["Authorization"].to_str().unwrap()), ("/cgs2/api/device/ws", "Bearer secret"));
            Ok(a)
        })
        .unwrap();
        // The next message of a type; the others in between do not matter.
        fn next(ws: &mut WebSocket<std::net::TcpStream>, kind: &str) -> Value {
            loop {
                if let Message::Text(t) = ws.read().unwrap() {
                    let v: Value = serde_json::from_str(&t).unwrap();
                    if v["type"] == kind {
                        return v;
                    }
                }
            }
        }
        let hello = next(&mut ws, "hello");
        assert_eq!(hello["docs"].as_object().unwrap().len(), NAMES.len());
        assert_eq!((&hello["docs"]["location"]["value"]["city"], &hello["docs"]["location"]["rev"]), (&json!("Tokyo"), &json!(0)));
        let send = |ws: &mut WebSocket<std::net::TcpStream>, v: Value| ws.send(Message::text(v.to_string())).unwrap();
        send(&mut ws, json!({"type": "synced", "name": "location", "rev": 1}));
        send(&mut ws, json!({"type": "set", "name": "sound", "rev": 2, "value": {"alarm": 30}}));
        assert_eq!(next(&mut ws, "ack"), json!({"type": "ack", "name": "sound", "rev": 2}));
        assert_eq!(read_json(&root.state("sound.json")).unwrap()["alarm"], 30);
        assert!(read_json(&root.run("ui-sync")).unwrap()["docs"]["sound"].is_u64());
        send(&mut ws, json!({"type": "set", "name": "sound", "rev": 3, "value": {"alarm": "loud"}}));
        assert!(next(&mut ws, "ack")["error"].is_string());
        std::fs::write(root.state("location.json"), r#"{"city": "Osaka", "latitude": 34.7, "longitude": 135.5}"#).unwrap();
        let doc = next(&mut ws, "doc");
        assert_eq!((&doc["name"], &doc["value"]["city"]), (&json!("location"), &json!("Osaka")));
        send(&mut ws, json!({"type": "call", "id": 7, "op": "nothing", "args": {}}));
        let r = next(&mut ws, "result");
        assert_eq!((&r["id"], &r["ok"]), (&json!(7), &json!(false)));
        send(&mut ws, json!({"type": "watch", "on": true}));
        assert_eq!(next(&mut ws, "state")["sensors"]["co2"], 600);
    }
}
