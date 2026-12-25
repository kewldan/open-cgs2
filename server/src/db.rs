//! What the server keeps, in SQLite: the documents, the sessions, the readings and the events.
use rusqlite::{params, Connection, OptionalExtension, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

const SESSION_DAYS: i64 = 90;
const SAMPLE_DAYS: i64 = 400;
const EVENTS_KEPT: i64 = 5000;
/// The same thing done again within this long is one event.
const SAME_EVENT_MS: i64 = 60_000;

/// The readings as history has them, and as the device's `sensors` state names them.
pub const METRICS: [&str; 8] = ["temperature", "humidity", "co2", "tvoc", "illuminance", "pm25", "pm10", "noise"];
/// The same in sensord's hourly files, which have no noise.
const HOURLY: [&str; 7] = ["temp", "humidity", "co2", "voc", "light", "pm25", "pm10"];

#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub rev: i64,
    pub acked: i64,
    pub error: Option<String>,
    pub value: Value,
}

pub struct Db(Mutex<Connection>);

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn digest(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

impl Db {
    pub fn open(path: &str) -> Result<Db> {
        let c = Connection::open(path)?;
        c.pragma_update(None, "journal_mode", "WAL")?;
        c.pragma_update(None, "synchronous", "NORMAL")?;
        let columns = |suffix: &str| METRICS.map(|m| format!("{m} REAL{suffix}")).join(", ");
        c.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS docs (name TEXT PRIMARY KEY, rev INTEGER NOT NULL, acked INTEGER NOT NULL, error TEXT, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS sessions (hash BLOB PRIMARY KEY, expires INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS samples (t INTEGER PRIMARY KEY, {0});
             CREATE TABLE IF NOT EXISTS hours (t INTEGER PRIMARY KEY, {0});
             CREATE TABLE IF NOT EXISTS events (id INTEGER PRIMARY KEY AUTOINCREMENT, at INTEGER NOT NULL, kind TEXT NOT NULL, name TEXT NOT NULL, text TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
            columns("")
        ))?;
        Ok(Db(Mutex::new(c)))
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn docs(&self) -> Result<BTreeMap<String, Doc>> {
        let c = self.lock();
        let mut q = c.prepare("SELECT name, rev, acked, error, value FROM docs")?;
        let rows = q.query_map([], |r| {
            let text: String = r.get(4)?;
            let value = serde_json::from_str(&text).unwrap_or(Value::Null);
            Ok((r.get(0)?, Doc { rev: r.get(1)?, acked: r.get(2)?, error: r.get(3)?, value }))
        })?;
        rows.collect()
    }

    pub fn save_doc(&self, name: &str, d: &Doc) -> Result<()> {
        self.lock().execute(
            "INSERT OR REPLACE INTO docs (name, rev, acked, error, value) VALUES (?, ?, ?, ?, ?)",
            params![name, d.rev, d.acked, d.error, d.value.to_string()],
        )?;
        Ok(())
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        self.lock().query_row("SELECT value FROM meta WHERE key = ?", [key], |r| r.get(0)).optional()
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.lock().execute("INSERT OR REPLACE INTO meta VALUES (?, ?)", [key, value])?;
        Ok(())
    }

    pub fn add_session(&self, token: &str) -> Result<()> {
        let c = self.lock();
        let now = now_ms() / 1000;
        c.execute("DELETE FROM sessions WHERE expires < ?", [now])?;
        c.execute("INSERT INTO sessions VALUES (?, ?)", params![digest(token), now + SESSION_DAYS * 86400])?;
        Ok(())
    }

    /// Whether the session is good; it then lives on.
    pub fn session(&self, token: &str) -> bool {
        let now = now_ms() / 1000;
        let c = self.lock();
        let expires: Option<i64> =
            c.query_row("SELECT expires FROM sessions WHERE hash = ?", [digest(token)], |r| r.get(0)).optional().unwrap_or(None);
        let Some(expires) = expires.filter(|e| *e > now) else { return false };
        // Written once a day at most.
        if expires < now + (SESSION_DAYS - 1) * 86400 {
            let _ = c.execute("UPDATE sessions SET expires = ? WHERE hash = ?", params![now + SESSION_DAYS * 86400, digest(token)]);
        }
        true
    }

    pub fn drop_session(&self, token: &str) {
        let _ = self.lock().execute("DELETE FROM sessions WHERE hash = ?", [digest(token)]);
    }

    /// Adds an event; None when it only renewed the last one, the same thing done again.
    pub fn add_event(&self, at: i64, kind: &str, name: &str, text: &str) -> Result<Option<Value>> {
        let c = self.lock();
        let last: Option<(i64, i64, String, String, String)> = c
            .query_row("SELECT id, at, kind, name, text FROM events ORDER BY id DESC LIMIT 1", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .optional()?;
        if let Some((id, before, k, n, t)) = last {
            if k == kind && n == name && t == text && at - before < SAME_EVENT_MS {
                c.execute("UPDATE events SET at = ? WHERE id = ?", [at, id])?;
                return Ok(None);
            }
        }
        c.execute("INSERT INTO events (at, kind, name, text) VALUES (?, ?, ?, ?)", params![at, kind, name, text])?;
        let id = c.last_insert_rowid();
        c.execute("DELETE FROM events WHERE id <= ?", [id - EVENTS_KEPT])?;
        Ok(Some(json!({"id": id, "at": at, "kind": kind, "name": name, "text": text})))
    }

    pub fn events(&self, before: i64) -> Result<Vec<Value>> {
        let c = self.lock();
        let mut q = c.prepare("SELECT id, at, kind, name, text FROM events WHERE id < ? ORDER BY id DESC LIMIT 50")?;
        let rows = q.query_map([before], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "at": r.get::<_, i64>(1)?, "kind": r.get::<_, String>(2)?,
                      "name": r.get::<_, String>(3)?, "text": r.get::<_, String>(4)?}))
        })?;
        rows.collect()
    }

    fn insert(c: &Connection, table: &str, t: i64, values: &[Option<f64>; 8]) -> Result<()> {
        c.prepare_cached(&format!("INSERT OR REPLACE INTO {table} VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)"))?.execute(params![
            t, values[0], values[1], values[2], values[3], values[4], values[5], values[6], values[7]
        ])?;
        Ok(())
    }

    /// The readings of the minute `t` (seconds) falls in.
    pub fn add_sample(&self, t: i64, sensors: &Value) -> Result<()> {
        let c = self.lock();
        let t = t - t % 60;
        Db::insert(&c, "samples", t, &METRICS.map(|m| sensors[m].as_f64()))?;
        if t % 86400 == 0 {
            c.execute("DELETE FROM samples WHERE t < ?", [t - SAMPLE_DAYS * 86400])?;
        }
        Ok(())
    }

    /// The device's hourly rows, for the time the server was not listening.
    pub fn add_hours(&self, v: &Value) -> Result<usize> {
        let Some(columns) = v["columns"].as_array() else { return Ok(0) };
        let at = |name: &str| columns.iter().position(|c| c == name);
        let Some(time) = at("time") else { return Ok(0) };
        let cols = HOURLY.map(at);
        let mut c = self.lock();
        let tx = c.transaction()?;
        let mut n = 0;
        for row in v["rows"].as_array().into_iter().flatten() {
            let Some(t) = row[time].as_i64().filter(|t| *t > 0 && t % 3600 == 0) else { continue };
            let mut values = [None; 8];
            for (i, col) in cols.iter().enumerate() {
                values[i] = col.and_then(|i| row[i].as_f64());
            }
            Db::insert(&tx, "hours", t, &values)?;
            n += 1;
        }
        tx.commit()?;
        Ok(n)
    }

    /// From when the device's hourly rows are wanted: the last hour known, or a year back.
    pub fn history_since(&self, now: i64) -> i64 {
        let last: Option<i64> = self.lock().query_row("SELECT max(t) FROM hours", [], |r| r.get(0)).unwrap_or(None);
        last.unwrap_or(0).max(now - 366 * 86400)
    }

    /// Means over `step` seconds from `from` to `to`: of the minutes heard live, and of the
    /// device's hours where there were none.
    pub fn history(&self, from: i64, to: i64, step: i64) -> Result<Value> {
        let from = from - from.rem_euclid(step);
        let mut buckets: BTreeMap<i64, [(f64, f64); 8]> = BTreeMap::new();
        let sums = METRICS.map(|m| format!("total({m}), count({m})")).join(", ");
        let c = self.lock();
        let read = |r: &rusqlite::Row| -> Result<(i64, [(f64, f64); 8])> {
            let mut v = [(0.0, 0.0); 8];
            for (i, v) in v.iter_mut().enumerate() {
                *v = (r.get(1 + 2 * i)?, r.get::<_, i64>(2 + 2 * i)? as f64);
            }
            Ok((r.get(0)?, v))
        };
        let mut q = c.prepare(&format!("SELECT t / ?1 * ?1, {sums} FROM samples WHERE t >= ?2 AND t < ?3 GROUP BY 1"))?;
        for row in q.query_map([step, from, to], read)? {
            let (t, v) = row?;
            buckets.insert(t, v);
        }
        let mut q = c.prepare(&format!(
            "SELECT t, {sums} FROM hours WHERE t >= ?1 - 3599 AND t < ?2
             AND NOT EXISTS (SELECT 1 FROM samples s WHERE s.t >= hours.t AND s.t < hours.t + 3600) GROUP BY t"
        ))?;
        for row in q.query_map([from, to], read)? {
            let (hour, v) = row?;
            // An hour fills each of the shorter steps in it, or weighs 60 minutes in a longer one.
            for t in (hour..hour + 3600).step_by(step.min(3600) as usize) {
                let t = t - t.rem_euclid(step);
                if t < from || t >= to {
                    continue;
                }
                let b = buckets.entry(t).or_default();
                for (b, v) in b.iter_mut().zip(v) {
                    *b = (b.0 + v.0 * 60.0, b.1 + v.1 * 60.0);
                }
            }
        }
        let rows: Vec<Value> = buckets
            .into_iter()
            .map(|(t, v)| {
                let mut row = vec![json!(t)];
                row.extend(v.iter().map(|(sum, n)| if *n > 0.0 { json!((sum / n * 100.0).round() / 100.0) } else { Value::Null }));
                Value::Array(row)
            })
            .collect();
        let mut columns = vec!["time"];
        columns.extend(METRICS);
        Ok(json!({"step": step, "columns": columns, "rows": rows}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_documents_and_sessions() {
        let db = Db::open(":memory:").unwrap();
        let d = Doc { rev: 3, acked: 2, error: Some("no".into()), value: json!({"a": 1}) };
        db.save_doc("screen", &d).unwrap();
        assert_eq!(db.docs().unwrap()["screen"], d);
        db.add_session("t").unwrap();
        assert!(db.session("t") && !db.session("u"));
        db.drop_session("t");
        assert!(!db.session("t"));
    }

    #[test]
    fn joins_the_same_event_done_again() {
        let db = Db::open(":memory:").unwrap();
        assert!(db.add_event(1000, "panel", "screen", "").unwrap().is_some());
        assert!(db.add_event(2000, "panel", "screen", "").unwrap().is_none());
        assert!(db.add_event(3000, "panel", "sound", "").unwrap().is_some());
        assert!(db.add_event(200_000, "panel", "sound", "").unwrap().is_some());
        let e = db.events(i64::MAX).unwrap();
        assert_eq!((e.len(), e[2]["at"].as_i64()), (3, Some(2000)));
    }

    #[test]
    fn history_fills_gaps_with_the_devices_hours() {
        let db = Db::open(":memory:").unwrap();
        db.add_sample(7200, &json!({"co2": 600})).unwrap();
        db.add_sample(7260, &json!({"co2": 800, "temperature": 21.5})).unwrap();
        let hours = json!({"columns": ["time", "temp", "co2"], "rows": [[3600, 20, 500], [7200, 30, 9999]]});
        assert_eq!(db.add_hours(&hours).unwrap(), 2);
        let h = db.history(3600, 10800, 3600).unwrap();
        // The second hour was heard live, so the device's row for it does not count.
        assert_eq!(h["rows"][0].as_array().unwrap()[1..=3].to_vec(), vec![json!(20.0), Value::Null, json!(500.0)]);
        assert_eq!(h["rows"][1][3], json!(700.0));
        let h = db.history(3600, 10800, 1800).unwrap();
        assert_eq!(h["rows"].as_array().unwrap().len(), 3);
        let h = db.history(0, 86400, 86400).unwrap();
        assert_eq!(h["rows"].as_array().unwrap().len(), 1);
        assert_eq!(db.history_since(10800), 7200);
    }
}
