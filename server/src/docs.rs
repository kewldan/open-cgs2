//! The settings' documents (docs/panel.md): what each may hold, checked before it is stored, and
//! their secrets, which are swapped for pointers on the way to the browser and put back after.
use serde_json::{json, Map, Value};

pub const NAMES: [&str; 14] = [
    "screen", "alarms", "sound", "ventilation", "ui", "market", "portfolio", "location", "github", "spotify", "fetch", "config",
    "calibration", "system",
];

/// Why a value was refused, and where in it (a JSON pointer).
#[derive(Debug, PartialEq)]
pub struct Invalid {
    pub path: String,
    pub error: String,
}

enum Kind {
    Bool,
    Int(i64, i64),
    Num(f64, f64),
    /// At most this many characters.
    Str(usize),
    /// Characters a name may have, for keys and codes: letters, digits and these; the length.
    Name(&'static str, usize),
    /// `HH:MM`
    Time,
    /// `HH:MM-HH:MM`
    Span,
    Url,
    Secret,
    IntOf(&'static [i64]),
    OneOf(&'static [&'static str]),
    Obj(&'static [(&'static str, Kind)]),
    List(&'static Kind, usize, usize),
    /// An object with free keys (letters, digits, `-` and `_`).
    Map(&'static Kind, usize),
    OrNull(&'static Kind),
    /// Either; the first is meant for scalars.
    Either(&'static Kind, &'static Kind),
}
use Kind::*;

const COIN: Kind = Obj(&[("symbol", Name("", 12)), ("pair", Name("", 24)), ("name", Str(40))]);
const CURRENCY: Kind = Obj(&[("code", Name("", 3)), ("name", Str(40))]);
const NIGHT: Kind = Obj(&[("on", Bool), ("from", Time), ("to", Time)]);
const PAGE: Kind = Obj(&[("id", OneOf(&["crypto", "rates", "github", "omniflow", "spotify", "plug"])), ("on", Bool)]);
const REQUEST: Kind = Obj(&[("url", Url), ("headers", Map(&Secret, 20)), ("every", Int(15, 86400))]);
const MQTT: Kind = Obj(&[
    ("host", Str(253)),
    ("port", Int(1, 65535)),
    ("username", Str(200)),
    ("password", Secret),
    ("tls", Bool),
    ("ca", Str(200)),
    ("interval", Int(1, 3600)),
    ("discovery_prefix", Str(100)),
]);
const ALARM: Kind = Obj(&[
    ("alarmId", Int(1, i32::MAX as i64)),
    ("hour", Int(0, 23)),
    ("minute", Int(0, 59)),
    ("displayTime", Time),
    ("repeatDays", List(&Int(1, 7), 0, 7)),
    ("onoff", Bool),
    ("delay", Bool),
    ("ringtoneKey", Name("-_", 64)),
]);

fn kind(name: &str) -> Option<&'static Kind> {
    Some(match name {
        "screen" => &Obj(&[
            ("auto", Bool),
            ("level", Int(20, 1000)),
            ("idle", IntOf(&[0, 1, 5, 10, 15, 30])),
            ("idle_charging", IntOf(&[0, 1, 5, 10, 15, 30])),
            ("night", NIGHT),
        ]),
        "alarms" => &List(&ALARM, 0, 50),
        "sound" => &Obj(&[
            ("alarm", Int(0, 100)),
            ("alert", Int(0, 100)),
            ("snooze_minutes", Int(1, 60)),
            ("swell_seconds", Int(0, 120)),
            ("voice", Int(0, 100)),
            ("voice_night", Int(0, 100)),
        ]),
        "ventilation" => &Obj(&[
            ("on", Bool),
            ("limit", Int(400, 5000)),
            ("rearm", Int(400, 5000)),
            ("repeat_minutes", Int(1, 1440)),
            ("quiet", Obj(&[("from", Time), ("to", Time)])),
        ]),
        "ui" => &Obj(&[
            ("clock24", Bool),
            ("battery_percentage", Bool),
            ("pages", List(&PAGE, 0, 6)),
            ("island", Obj(&[("update", Bool), ("alarm", Bool), ("music", Bool), ("co2", Bool)])),
        ]),
        "market" => &Obj(&[("coins", List(&COIN, 1, 6)), ("currencies", List(&CURRENCY, 1, 6))]),
        "portfolio" => &Map(&Either(&Num(0.0, 1e15), &Obj(&[("amount", Num(0.0, 1e15)), ("cost", OrNull(&Num(0.0, 1e15)))])), 20),
        "location" => &Obj(&[("city", Str(80)), ("latitude", Num(-90.0, 90.0)), ("longitude", Num(-180.0, 180.0))]),
        "github" => &Obj(&[("user", Name("-", 39)), ("token", Secret), ("repos", List(&Name("-_.", 100), 0, 3))]),
        "spotify" => &Obj(&[("client_id", Name("", 64)), ("client_secret", Secret), ("refresh_token", Secret)]),
        "fetch" => &Map(&REQUEST, 20),
        "config" => &Obj(&[
            ("device", Obj(&[("name", Str(60)), ("area", Str(60))])),
            ("mqtt", OrNull(&MQTT)),
            ("particulate", Obj(&[("night", Span)])),
        ]),
        "calibration" => {
            &Obj(&[("humidity_scale", Num(0.5, 1.5)), ("temperature_offset", Num(-10.0, 10.0)), ("humidity_offset", Num(-20.0, 20.0))])
        }
        "system" => &Obj(&[
            ("timezone", Name("/_+-", 64)),
            ("ntp_server", Name(".-:", 253)),
            ("updates", Obj(&[("on", Bool), ("from", Str(200))])),
            ("perf_overlay", Bool),
            ("new_year", Bool),
        ]),
        _ => return None,
    })
}

fn time(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && [0, 1, 3, 4].iter().all(|i| b[*i].is_ascii_digit())
        && (b[0] - b'0') * 10 + (b[1] - b'0') < 24
        && b[3] < b'6'
}

fn plain(s: &str, max: usize) -> bool {
    s.chars().count() <= max && !s.chars().any(char::is_control)
}

/// A key as a step of a JSON pointer.
fn step(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

fn check(k: &Kind, v: &Value, path: &str, old: &Value) -> Result<Value, Invalid> {
    let bad = |error: &str| Err(Invalid { path: path.into(), error: error.into() });
    let text = |ok: &dyn Fn(&str) -> bool, error: &str| match v.as_str() {
        Some(s) if ok(s) => Ok(v.clone()),
        _ => bad(error),
    };
    match k {
        Bool if v.is_boolean() => Ok(v.clone()),
        Bool => bad("must be true or false"),
        Int(min, max) => match v.as_i64().or_else(|| v.as_f64().filter(|f| f.fract() == 0.0 && f.abs() < 1e15).map(|f| f as i64)) {
            Some(n) if (min..=max).contains(&&n) => Ok(json!(n)),
            _ => bad(&format!("must be a whole number from {min} to {max}")),
        },
        Num(min, max) => match v.as_f64() {
            Some(n) if (min..=max).contains(&&n) => Ok(v.clone()),
            _ => bad(&format!("must be a number from {min} to {max}")),
        },
        IntOf(list) => match v.as_i64() {
            Some(n) if list.contains(&n) => Ok(v.clone()),
            _ => bad(&format!("must be one of {list:?}")),
        },
        OneOf(list) => text(&|s| list.contains(&s), &format!("must be one of {}", list.join(", "))),
        Str(max) => text(&|s| plain(s, *max), &format!("must be text of at most {max} characters")),
        Name(extra, max) => text(
            &|s| s.len() <= *max && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c)),
            &format!("must be at most {max} letters and digits"),
        ),
        Time => text(&time, "must be a time, HH:MM"),
        Span => text(&|s| s.split_once('-').is_some_and(|(a, b)| time(a) && time(b)), "must be HH:MM-HH:MM"),
        Url => text(
            &|s| plain(s, 2000) && !s.contains(' ') && ["https://", "http://"].iter().any(|p| s.len() > p.len() && s.starts_with(p)),
            "must be an http or https address",
        ),
        Secret => match v {
            Value::String(s) if plain(s, 4000) => Ok(v.clone()),
            // A pointer back to a secret that is already there, and to nothing else in the document.
            Value::Object(o) => match o.get("$secret").and_then(Value::as_str) {
                Some(p) if o.len() == 1 => match old.pointer(p) {
                    Some(Value::String(s)) if secret_at(p, old) => Ok(json!(s)),
                    _ => bad("the saved secret is gone: enter it again"),
                },
                _ => bad("must be text"),
            },
            _ => bad("must be text"),
        },
        Obj(fields) => {
            let Some(o) = v.as_object() else { return bad("must be an object") };
            if let Some(key) = o.keys().find(|k| !fields.iter().any(|(f, _)| f == k)) {
                return Err(Invalid { path: format!("{path}/{}", step(key)), error: "is not a setting".into() });
            }
            let mut out = Map::new();
            for (f, k) in *fields {
                if let Some(v) = o.get(*f) {
                    out.insert((*f).into(), check(k, v, &format!("{path}/{f}"), old)?);
                }
            }
            Ok(Value::Object(out))
        }
        List(k, min, max) => match v.as_array() {
            Some(a) if (min..=max).contains(&&a.len()) => {
                a.iter().enumerate().map(|(i, v)| check(k, v, &format!("{path}/{i}"), old)).collect::<Result<Vec<_>, _>>().map(Value::Array)
            }
            _ => bad(&format!("must be a list of {min} to {max}")),
        },
        Map(k, max) => {
            let Some(o) = v.as_object().filter(|o| o.len() <= *max) else { return bad(&format!("must hold at most {max}")) };
            let mut out = serde_json::Map::new();
            for (key, v) in o {
                let path = format!("{path}/{}", step(key));
                if key.is_empty() || key.len() > 64 || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                    return Err(Invalid { path, error: "must be named with letters, digits, - and _".into() });
                }
                out.insert(key.clone(), check(k, v, &path, old)?);
            }
            Ok(Value::Object(out))
        }
        OrNull(_) if v.is_null() => Ok(Value::Null),
        OrNull(k) => check(k, v, path, old),
        Either(a, b) => {
            if v.is_object() {
                check(b, v, path, old)
            } else {
                check(a, v, path, old)
            }
        }
    }
}

thread_local! {
    static CHECKED: std::cell::Cell<Option<&'static Kind>> = const { std::cell::Cell::new(None) };
}

/// Whether the pointer leads to a secret of the document being checked.
fn secret_at(pointer: &str, old: &Value) -> bool {
    let Some(k) = CHECKED.get() else { return false };
    mask_with(k, old, "").pointer(pointer).is_some_and(|m| m["$secret"] == pointer)
}

/// `value` as it is to be stored, its secrets put back from `old`.
pub fn accept(name: &str, value: &Value, old: &Value) -> Result<Value, Invalid> {
    let root = |error: &str| Invalid { path: String::new(), error: error.into() };
    let k = kind(name).ok_or_else(|| root("no such document"))?;
    CHECKED.set(Some(k));
    let v = check(k, value, "", old);
    CHECKED.set(None);
    let v = v?;
    let unique = |list: &Value, key: &str| {
        let a = list.as_array().map_or(&[][..], |a| a);
        a.iter().enumerate().find(|(i, x)| a[..*i].iter().any(|y| y[key] == x[key])).map(|(i, _)| i)
    };
    match name {
        "ventilation" => {
            let get = |k: &str, default| v[k].as_i64().unwrap_or(default);
            if get("rearm", 850) >= get("limit", 1000) {
                return Err(Invalid { path: "/rearm".into(), error: "must be below the limit".into() });
            }
        }
        "alarms" => {
            for (i, a) in v.as_array().into_iter().flatten().enumerate() {
                for k in ["alarmId", "hour", "minute"] {
                    if a[k].is_null() {
                        return Err(Invalid { path: format!("/{i}/{k}"), error: "is missing".into() });
                    }
                }
            }
            if let Some(i) = unique(&v, "alarmId") {
                return Err(Invalid { path: format!("/{i}/alarmId"), error: "is used twice".into() });
            }
        }
        "ui" => {
            if let Some(i) = unique(&v["pages"], "id") {
                return Err(Invalid { path: format!("/pages/{i}/id"), error: "is there twice".into() });
            }
        }
        "fetch" => {
            for (key, r) in v.as_object().into_iter().flatten() {
                if r["url"].is_null() {
                    return Err(Invalid { path: format!("/{key}/url"), error: "is missing".into() });
                }
            }
        }
        "system" => {
            let from = v["updates"]["from"].as_str().unwrap_or("");
            let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c)) && !s.contains("..");
            if !from.is_empty() && !from.split_once(' ').is_some_and(|(repo, tag)| ok(repo) && repo.matches('/').count() == 1 && ok(tag)) {
                return Err(Invalid { path: "/updates/from".into(), error: "must be OWNER/REPO TAG".into() });
            }
        }
        _ => {}
    }
    Ok(v)
}

fn mask_with(k: &Kind, v: &Value, path: &str) -> Value {
    match (k, v) {
        (Secret, Value::String(s)) if s.is_empty() => json!(""),
        (Secret, Value::Null) => json!(""),
        (Secret, _) => json!({ "$secret": path }),
        (Obj(fields), Value::Object(o)) => o
            .iter()
            .map(|(key, v)| {
                let at = format!("{path}/{}", step(key));
                let masked = match fields.iter().find(|(f, _)| f == key) {
                    Some((_, k)) => mask_with(k, v, &at),
                    // Something the device keeps there that is not in the contract: say nothing of it.
                    None => Value::Null,
                };
                (key.clone(), masked)
            })
            .filter(|(key, _)| fields.iter().any(|(f, _)| f == key))
            .collect::<Map<_, _>>()
            .into(),
        (Kind::Map(k, _), Value::Object(o)) => {
            o.iter().map(|(key, v)| (key.clone(), mask_with(k, v, &format!("{path}/{}", step(key))))).collect::<Map<_, _>>().into()
        }
        (List(k, ..), Value::Array(a)) => a.iter().enumerate().map(|(i, v)| mask_with(k, v, &format!("{path}/{i}"))).collect(),
        (OrNull(k), v) if !v.is_null() => mask_with(k, v, path),
        (Either(_, k), Value::Object(_)) => mask_with(k, v, path),
        _ => v.clone(),
    }
}

/// `value` as the browser may see it.
pub fn mask(name: &str, value: &Value) -> Value {
    kind(name).map_or(Value::Null, |k| mask_with(k, value, ""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_document_has_a_shape() {
        assert!(NAMES.iter().all(|n| kind(n).is_some()));
        assert!(accept("nope", &json!({}), &Value::Null).is_err());
    }

    #[test]
    fn checks_ranges_and_says_where() {
        let e = accept("screen", &json!({"level": 5}), &Value::Null).unwrap_err();
        assert_eq!(e.path, "/level");
        assert_eq!(accept("screen", &json!({"night": {"from": "24:00"}}), &Value::Null).unwrap_err().path, "/night/from");
        assert_eq!(accept("screen", &json!({"nope": 1}), &Value::Null).unwrap_err().path, "/nope");
        assert_eq!(accept("ventilation", &json!({"limit": 800}), &Value::Null).unwrap_err().path, "/rearm");
        assert!(accept("system", &json!({"updates": {"from": "a/b c"}}), &Value::Null).is_ok());
        assert!(accept("system", &json!({"updates": {"from": "a/b/../c d"}}), &Value::Null).is_err());
        assert!(accept("portfolio", &json!({"BTC": 1, "ETH": {"amount": 1.5, "cost": 10}}), &Value::Null).is_ok());
        let a = json!({"alarmId": 1, "hour": 7, "minute": 30});
        assert!(accept("alarms", &json!([a]), &Value::Null).is_ok());
        assert_eq!(accept("alarms", &json!([a, a]), &Value::Null).unwrap_err().path, "/1/alarmId");
    }

    #[test]
    fn secrets_go_out_as_pointers_and_come_back() {
        let old = json!({"a": {"url": "https://x.example/", "headers": {"Authorization": "Bearer s", "Empty": ""}}});
        let seen = mask("fetch", &old);
        assert_eq!(seen["a"]["headers"], json!({"Authorization": {"$secret": "/a/headers/Authorization"}, "Empty": ""}));
        assert_eq!(accept("fetch", &seen, &old).unwrap(), old);
        // Renamed, it keeps its secret.
        let renamed = json!({"b": seen["a"]});
        assert_eq!(accept("fetch", &renamed, &old).unwrap()["b"]["headers"]["Authorization"], "Bearer s");
        // A pointer to anything but a secret is refused, and so is one where no secret goes.
        let mut other = seen.clone();
        other["a"]["headers"]["Authorization"] = json!({"$secret": "/a/url"});
        assert!(accept("fetch", &other, &old).is_err());
        other["a"]["url"] = json!({"$secret": "/a/headers/Authorization"});
        assert!(accept("fetch", &other, &old).is_err());
    }

    #[test]
    fn masks_what_is_nested_and_what_is_unknown() {
        let v = json!({"mqtt": {"host": "h", "password": "p"}, "token": "leak"});
        assert_eq!(mask("config", &v), json!({"mqtt": {"host": "h", "password": {"$secret": "/mqtt/password"}}}));
        assert_eq!(mask("config", &json!({"mqtt": null})), json!({"mqtt": null}));
        assert_eq!(mask("github", &json!({"token": "t"}))["token"]["$secret"], "/token");
    }
}
