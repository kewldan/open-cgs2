//! What the screen is told, in /run/open-cgs2/ui-sync, which it reads every second (Link.qml):
//! `{"docs": {NAME: n}, "cmds": [{"n", "op", …}], "screen": bool}`. `n` rises and is the time in ms: the screen
//! reads a document again, or carries a command out, when its number is above the last one seen.
use crate::root::Root;
use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// A command older than this is not for a screen that starts now.
const KEEP_MS: u64 = 30_000;

#[derive(Default)]
struct State {
    last: u64,
    docs: Map<String, Value>,
    cmds: Vec<Value>,
    dark: bool,
}

#[derive(Clone)]
pub struct Ui {
    root: Root,
    state: Arc<Mutex<State>>,
}

impl Ui {
    pub fn new(root: &Root) -> Ui {
        Ui { root: root.clone(), state: Arc::default() }
    }

    fn update(&self, f: impl FnOnce(&mut State, u64)) -> Result<(), String> {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        s.last = now.max(s.last + 1);
        let n = s.last;
        s.cmds.retain(|c| c["n"].as_u64().is_some_and(|c| c + KEEP_MS > n));
        f(&mut s, n);
        let path = self.root.run("ui-sync");
        let tmp = format!("{path}.tmp");
        std::fs::write(&tmp, json!({"docs": s.docs, "cmds": s.cmds, "screen": !s.dark}).to_string())
            .and_then(|_| std::fs::rename(&tmp, &path))
            .map_err(|e| e.to_string())
    }

    /// Document `name`'s file has changed.
    pub fn changed(&self, name: &str) {
        if let Err(e) = self.update(|s, n| drop(s.docs.insert(name.into(), json!(n)))) {
            crate::log(format!("ui-sync: {e}"));
        }
    }

    /// Whether the backlight is on, so that the screen rests while it is not.
    pub fn screen(&self, on: bool) {
        if self.state.lock().unwrap_or_else(|e| e.into_inner()).dark != on {
            return;
        }
        if let Err(e) = self.update(|s, _| s.dark = !on) {
            crate::log(format!("ui-sync: {e}"));
        }
    }

    pub fn command(&self, mut cmd: Value) -> Result<(), String> {
        self.update(|s, n| {
            cmd["n"] = json!(n);
            s.cmds.push(cmd);
        })
    }
}
