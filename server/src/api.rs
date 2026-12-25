//! HTTP and the two WebSockets, as docs/panel.md lists them.
use crate::auth::{self, Tries};
use crate::docs::Invalid;
use crate::hub::{CallError, Hub};
use crate::{db, spotify};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, DefaultBodyLimit, FromRequestParts, Path, Query, Request, State};
use axum::http::{header, request::Parts, uri::PathAndQuery, HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::broadcast::error::RecvError;
use tower::util::MapRequest;
use tower_http::compression::CompressionLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;

const MAX_BODY: usize = 256 * 1024;
/// A year of the device's hours is the largest thing it sends.
const MAX_MESSAGE: usize = 4 * 1024 * 1024;
const PING: Duration = Duration::from_secs(20);
const SILENCE: Duration = Duration::from_secs(60);
/// How long a sign-in to Spotify may take.
const SIGN_IN: Duration = Duration::from_secs(600);
const CSP: &str = "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
    connect-src 'self' https://geocoding-api.open-meteo.com; frame-ancestors 'none'; base-uri 'self'; form-action 'self'";

pub struct App {
    pub hub: Arc<Hub>,
    pub password: String,
    pub device_token: String,
    pub base: String,
    pub public_url: String,
    pub files: PathBuf,
    pub tries: Tries,
    /// The sign-in to Spotify under way: its state, and since when.
    pub spotify: Mutex<Option<(String, Instant)>>,
}

type Shared = State<Arc<App>>;

fn error(status: StatusCode, text: impl Into<String>) -> Response {
    (status, Json(json!({"error": text.into()}))).into_response()
}

fn broken(e: impl std::fmt::Display) -> Response {
    eprintln!("{e}");
    error(StatusCode::INTERNAL_SERVER_ERROR, "the server's storage failed")
}

/// Where the request comes from: the proxy in front puts its peer last.
struct Client(IpAddr);

impl<S: Send + Sync> FromRequestParts<S> for Client {
    type Rejection = StatusCode;
    async fn from_request_parts(p: &mut Parts, _: &S) -> Result<Client, StatusCode> {
        let peer = p.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip()).ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
        let sent = p.headers.get_all("x-forwarded-for").iter().next_back().and_then(|v| v.to_str().ok()?.rsplit(',').next()?.trim().parse().ok());
        // Only a proxy on this machine or its private network is believed.
        let private = match peer.to_canonical() {
            IpAddr::V4(a) => a.is_private() || a.is_loopback(),
            IpAddr::V6(a) => a.is_loopback() || a.is_unique_local(),
        };
        Ok(Client(sent.filter(|_| private).unwrap_or(peer)))
    }
}

/// Everything behind it needs a session, and a write must be JSON from this very site.
async fn guard(State(app): Shared, r: Request, next: Next) -> Response {
    if !auth::token(r.headers()).is_some_and(|t| app.hub.db.session(t)) {
        return error(StatusCode::UNAUTHORIZED, "sign in");
    }
    if let Some(e) = foreign(r.method(), r.headers()) {
        return e;
    }
    next.run(r).await
}

fn foreign(method: &Method, h: &HeaderMap) -> Option<Response> {
    let site = h.get("sec-fetch-site").and_then(|v| v.to_str().ok());
    // Without it (an old browser) the cookie's SameSite and the JSON type still hold.
    if site.is_some_and(|s| s != "same-origin" && s != "none") {
        return Some(error(StatusCode::FORBIDDEN, "another site"));
    }
    let json = h.get(header::CONTENT_TYPE).is_some_and(|v| v.as_bytes().starts_with(b"application/json"));
    (*method != Method::GET && *method != Method::HEAD && !json).then(|| error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "JSON only"))
}

#[derive(Deserialize)]
struct Login {
    password: String,
}

async fn login(State(app): Shared, Client(ip): Client, h: HeaderMap, Json(l): Json<Login>) -> Response {
    if let Err(wait) = app.tries.take(ip) {
        return ([(header::RETRY_AFTER, wait.to_string())], error(StatusCode::TOO_MANY_REQUESTS, "too many tries")).into_response();
    }
    if !auth::same(&l.password, &app.password) {
        return error(StatusCode::UNAUTHORIZED, "wrong password");
    }
    app.tries.forget(ip);
    let token = match auth::random() {
        Ok(t) => t,
        Err(e) => return broken(e),
    };
    if let Err(e) = app.hub.db.add_session(&token) {
        return broken(e);
    }
    let secure = h.get("x-forwarded-proto").is_some_and(|v| v == "https");
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, auth::cookie(Some(&token), &app.base, secure))]).into_response()
}

async fn logout(State(app): Shared, h: HeaderMap) -> Response {
    if let Some(t) = auth::token(&h) {
        app.hub.db.drop_session(t);
    }
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, auth::cookie(None, &app.base, false))]).into_response()
}

async fn save(State(app): Shared, Path(name): Path<String>, Json(v): Json<Value>) -> Response {
    let Some(value) = v.get("value") else { return error(StatusCode::BAD_REQUEST, "no value") };
    match app.hub.put(&name, value) {
        Ok(rev) => Json(json!({"rev": rev})).into_response(),
        Err(Invalid { path, error }) => (StatusCode::BAD_REQUEST, Json(json!({"error": error, "path": path}))).into_response(),
    }
}

async fn call(State(app): Shared, Json(v): Json<Value>) -> Response {
    let args = v.get("args").cloned().unwrap_or_else(|| json!({}));
    match app.hub.call(v["op"].as_str().unwrap_or(""), &args).await {
        Ok(value) => Json(json!({"value": value})).into_response(),
        Err(CallError::Unknown) => error(StatusCode::BAD_REQUEST, "no such operation"),
        Err(CallError::Refused(e)) => error(StatusCode::BAD_GATEWAY, e),
        Err(CallError::Away) => error(StatusCode::GATEWAY_TIMEOUT, "the device is away"),
    }
}

#[derive(Deserialize)]
struct Range {
    range: String,
}

async fn history(State(app): Shared, Query(q): Query<Range>) -> Response {
    let (span, step) = match q.range.as_str() {
        "24h" => (86400, 300),
        "7d" => (7 * 86400, 1800),
        "30d" => (30 * 86400, 7200),
        "1y" => (365 * 86400, 86400),
        _ => return error(StatusCode::BAD_REQUEST, "no such range"),
    };
    let now = db::now_ms() / 1000;
    match tokio::task::spawn_blocking(move || app.hub.db.history(now - span, now + 1, step)).await {
        Ok(Ok(v)) => Json(v).into_response(),
        Ok(Err(e)) => broken(e),
        Err(e) => broken(e),
    }
}

#[derive(Deserialize)]
struct Before {
    before: Option<i64>,
}

async fn events(State(app): Shared, Query(q): Query<Before>) -> Response {
    match app.hub.db.events(q.before.unwrap_or(i64::MAX)) {
        Ok(e) => Json(json!({"events": e})).into_response(),
        Err(e) => broken(e),
    }
}

// Spotify.

fn redirect_uri(app: &App) -> String {
    format!("{}/api/spotify/callback", app.public_url)
}

fn back(app: &App, result: &str) -> Response {
    Redirect::to(&format!("{}/integrations/?spotify={result}", app.base)).into_response()
}

async fn spotify_login(State(app): Shared) -> Response {
    let v = app.hub.value("spotify");
    let id = v["client_id"].as_str().unwrap_or("");
    if app.public_url.is_empty() || id.is_empty() || v["client_secret"].as_str().unwrap_or("").is_empty() {
        return back(&app, "error");
    }
    let state = match auth::random() {
        Ok(s) => s,
        Err(e) => return broken(e),
    };
    let url = spotify::authorize(id, &redirect_uri(&app), &state);
    *app.spotify.lock().unwrap_or_else(|e| e.into_inner()) = Some((state, Instant::now()));
    Redirect::to(&url).into_response()
}

#[derive(Deserialize)]
struct Callback {
    code: Option<String>,
    state: Option<String>,
}

/// Comes from Spotify's site, so without the (SameSite=Strict) session cookie: `state`, which only
/// a signed-in browser was given, stands in for it, once.
async fn spotify_callback(State(app): Shared, Query(q): Query<Callback>) -> Response {
    let given = q.state.unwrap_or_default();
    let ours = {
        let mut s = app.spotify.lock().unwrap_or_else(|e| e.into_inner());
        match &*s {
            Some((state, at)) if at.elapsed() < SIGN_IN && auth::same(state, &given) => s.take().is_some(),
            _ => false,
        }
    };
    let Some(code) = q.code.filter(|_| ours) else { return back(&app, "error") };
    let v = app.hub.value("spotify");
    let text = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let (id, secret, redirect) = (text("client_id"), text("client_secret"), redirect_uri(&app));
    let token = tokio::task::spawn_blocking(move || spotify::exchange(&id, &secret, &redirect, &code)).await;
    match token.map_err(|e| e.to_string()).and_then(|r| r) {
        Ok(token) => {
            let saved = app.hub.edit("spotify", |old| {
                let mut v = old.clone();
                v["refresh_token"] = json!(token);
                Ok(v)
            });
            back(&app, if saved.is_ok() { "ok" } else { "error" })
        }
        Err(e) => {
            app.hub.event("error", "spotify", &e);
            back(&app, "error")
        }
    }
}

// The WebSockets.

async fn browser_ws(State(app): Shared, h: HeaderMap, ws: WebSocketUpgrade) -> Response {
    let token = auth::token(&h).unwrap_or("").to_string();
    ws.max_message_size(1024).on_upgrade(move |ws| browser(app, token, ws))
}

async fn browser(app: Arc<App>, token: String, ws: WebSocket) {
    let (mut tx, mut rx) = ws.split();
    let (snapshot, mut changes, _viewer) = app.hub.watch();
    let mut ping = tokio::time::interval(PING);
    let mut heard = Instant::now();
    if tx.send(Message::Text(snapshot.to_string().into())).await.is_err() {
        return;
    }
    loop {
        let out = tokio::select! {
            m = changes.recv() => match m {
                Ok(t) => Message::Text((&*t).into()),
                // Too slow to follow: it reconnects and starts from a new snapshot.
                Err(RecvError::Lagged(_) | RecvError::Closed) => break,
            },
            _ = ping.tick() => {
                if heard.elapsed() > SILENCE || !app.hub.db.session(&token) {
                    break;
                }
                Message::Ping(Default::default())
            }
            m = rx.next() => match m {
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {
                    heard = Instant::now();
                    continue;
                }
            },
        };
        // A browser gone without a word must not hold the loop.
        if !matches!(tokio::time::timeout(PING, tx.send(out)).await, Ok(Ok(()))) {
            break;
        }
    }
}

async fn device_ws(State(app): Shared, Client(ip): Client, h: HeaderMap, ws: WebSocketUpgrade) -> Response {
    let sent = h.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()?.strip_prefix("Bearer ")).unwrap_or("");
    if !auth::same(sent, &app.device_token) {
        eprintln!("device: wrong token from {ip}");
        return error(StatusCode::UNAUTHORIZED, "token");
    }
    ws.max_message_size(MAX_MESSAGE).max_frame_size(MAX_MESSAGE).on_upgrade(move |ws| device(app.hub.clone(), ws))
}

async fn device(hub: Arc<Hub>, ws: WebSocket) {
    let (mut tx, mut rx) = ws.split();
    let (id, mut out) = hub.connect();
    let mut ping = tokio::time::interval(PING);
    let mut heard = Instant::now();
    loop {
        let message = tokio::select! {
            m = out.recv() => match m {
                Some(t) => Message::Text(t.into()),
                None => break,
            },
            _ = ping.tick() => {
                if heard.elapsed() > SILENCE {
                    break;
                }
                Message::Ping(Default::default())
            }
            m = rx.next() => {
                let m = match m {
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(m)) => m,
                };
                heard = Instant::now();
                hub.alive(id);
                if let Message::Text(t) = m {
                    if serde_json::from_str(&t).is_ok_and(|v| hub.heard(id, &v)) {
                        tokio::spawn(backfill(hub.clone()));
                    }
                }
                continue;
            }
        };
        if !matches!(tokio::time::timeout(PING, tx.send(message)).await, Ok(Ok(()))) {
            break;
        }
    }
    hub.disconnect(id);
}

/// Asks the device for the hours since the last ones known.
async fn backfill(hub: Arc<Hub>) {
    let since = hub.db.history_since(db::now_ms() / 1000);
    if let Ok(v) = hub.call("history", &json!({"since": since})).await {
        let done = tokio::task::spawn_blocking(move || hub.db.add_hours(&v)).await;
        if let Ok(Err(e)) = done {
            eprintln!("history: {e}");
        }
    }
}

/// `/PREFIX/x` as `/x`; a path without the prefix stays, for a proxy that strips it.
fn strip(base: &str, uri: &Uri) -> Option<Uri> {
    let rest = uri.path_and_query()?.as_str().strip_prefix(base).filter(|_| !base.is_empty())?;
    let rest = match rest.as_bytes().first() {
        Some(b'/') => rest.to_string(),
        None | Some(b'?') => format!("/{rest}"),
        _ => return None,
    };
    let mut parts = uri.clone().into_parts();
    parts.path_and_query = Some(rest.parse::<PathAndQuery>().ok()?);
    Uri::from_parts(parts).ok()
}

async fn caching(r: Request, next: Next) -> Response {
    // Next.js names these by their content.
    let fixed = r.uri().path().starts_with("/_next/static/");
    let mut a = next.run(r).await;
    let value = if fixed && a.status().is_success() { "public, max-age=31536000, immutable" } else { "no-cache" };
    a.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(value));
    a
}

pub fn router(app: App) -> Router {
    let files = ServeDir::new(&app.files).not_found_service(ServeFile::new(app.files.join("404.html")));
    let app = Arc::new(app);
    let mine = Router::new()
        .route("/logout", post(logout))
        .route("/me", get(|| async { StatusCode::NO_CONTENT }))
        .route("/docs/{name}", put(save))
        .route("/call", post(call))
        .route("/history", get(history))
        .route("/events", get(events))
        .route("/spotify/login", get(spotify_login))
        .route("/ws", get(browser_ws))
        .route_layer(middleware::from_fn_with_state(app.clone(), guard));
    let api = Router::new()
        .route("/login", post(login))
        .route("/spotify/callback", get(spotify_callback))
        .route("/device/ws", get(device_ws))
        .merge(mine)
        .fallback(|| async { error(StatusCode::NOT_FOUND, "not found") })
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, HeaderValue::from_static("no-store")))
        .with_state(app);
    let files = Router::new().fallback_service(files).layer(middleware::from_fn(caching)).layer(CompressionLayer::new());
    let set = |name: &'static str, value: &'static str| {
        SetResponseHeaderLayer::overriding(HeaderName::from_static(name), HeaderValue::from_static(value))
    };
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .nest("/api", api)
        .fallback_service(files)
        .layer(set("content-security-policy", CSP))
        .layer(set("x-content-type-options", "nosniff"))
        .layer(set("referrer-policy", "same-origin"))
        .layer(set("strict-transport-security", "max-age=31536000"))
}

pub fn service(app: App) -> MapRequest<Router, impl FnMut(Request) -> Request + Clone> {
    let base = app.base.clone();
    MapRequest::new(router(app), move |mut r: Request| {
        if let Some(uri) = strip(&base, r.uri()) {
            *r.uri_mut() = uri;
        }
        r
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio_tungstenite::tungstenite::{self, client::IntoClientRequest};

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn strips_the_base_path() {
        let s = |u: &str| strip("/cgs2", &u.parse().unwrap()).map(|u| u.to_string());
        assert_eq!(s("/cgs2/api/me?x=1").as_deref(), Some("/api/me?x=1"));
        assert_eq!(s("/cgs2").as_deref(), Some("/"));
        assert_eq!(s("/cgs2?a").as_deref(), Some("/?a"));
        assert_eq!((s("/cgs22/x"), s("/api/me")), (None, None));
        assert_eq!(strip("", &"/x".parse().unwrap()), None);
    }

    async fn start() -> (SocketAddr, Arc<Hub>) {
        let hub = Arc::new(Hub::new(db::Db::open(":memory:").unwrap()).unwrap());
        let app = App {
            hub: hub.clone(),
            password: "correct horse".into(),
            device_token: TOKEN.into(),
            base: "/cgs2".into(),
            public_url: String::new(),
            files: "/nonexistent".into(),
            tries: Default::default(),
            spotify: Default::default(),
        };
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        let s = axum::ServiceExt::<Request>::into_make_service_with_connect_info::<SocketAddr>(service(app));
        tokio::spawn(async move { axum::serve(l, s).await });
        (addr, hub)
    }

    /// The status, the cookie set and the body.
    async fn http(addr: SocketAddr, method: &'static str, path: &str, cookie: &str, body: &str) -> (u16, String, String) {
        let (url, cookie, body) = (format!("http://{addr}{path}"), cookie.to_string(), body.to_string());
        tokio::task::spawn_blocking(move || {
            let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).build().into();
            let r = axum::http::Request::builder().method(method).uri(url).header("cookie", cookie).header("content-type", "application/json");
            let mut a = agent.run(r.body(body).unwrap()).unwrap();
            let set = a.headers().get("set-cookie").map_or("", |v| v.to_str().unwrap()).split(';').next().unwrap_or("").to_string();
            (a.status().as_u16(), set, a.body_mut().read_to_string().unwrap())
        })
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn needs_the_password() {
        let (addr, _) = start().await;
        assert_eq!(http(addr, "GET", "/cgs2/api/me", "", "").await.0, 401);
        assert_eq!(http(addr, "PUT", "/api/docs/sound", "cgs2_session=x", r#"{"value":{}}"#).await.0, 401);
        for _ in 0..6 {
            assert_eq!(http(addr, "POST", "/api/login", "", r#"{"password":"wrong"}"#).await.0, 401);
        }
        assert_eq!(http(addr, "POST", "/api/login", "", r#"{"password":"correct horse"}"#).await.0, 429);
        assert_eq!(http(addr, "GET", "/api/spotify/callback?code=x&state=", "", "").await.0, 303);
    }

    #[tokio::test]
    async fn a_setting_reaches_the_device_and_an_operation_comes_back() {
        let (addr, hub) = start().await;
        let (status, cookie, _) = http(addr, "POST", "/cgs2/api/login", "", r#"{"password":"correct horse"}"#).await;
        assert_eq!(status, 204);
        assert_eq!(http(addr, "GET", "/api/me", &cookie, "").await.0, 204);
        assert_eq!(http(addr, "POST", "/api/call", &cookie, r#"{"op":"reboot"}"#).await.0, 504);

        let mut r = format!("ws://{addr}/cgs2/api/device/ws").into_client_request().unwrap();
        assert!(tokio_tungstenite::connect_async(r.clone()).await.is_err());
        r.headers_mut().insert("authorization", format!("Bearer {TOKEN}").parse().unwrap());
        let (mut ws, _) = tokio_tungstenite::connect_async(r).await.unwrap();
        let text = |v: Value| tungstenite::Message::Text(v.to_string().into());
        ws.send(text(json!({"type": "hello", "proto": 1, "docs": {}}))).await.unwrap();

        // The device does as it is told until the reboot.
        let device = tokio::spawn(async move {
            let mut set = Value::Null;
            while let Some(Ok(m)) = ws.next().await {
                let tungstenite::Message::Text(t) = m else { continue };
                let v: Value = serde_json::from_str(&t).unwrap();
                match v["type"].as_str().unwrap() {
                    "set" => {
                        ws.send(text(json!({"type": "ack", "name": v["name"], "rev": v["rev"]}))).await.unwrap();
                        set = v;
                    }
                    "call" => {
                        let value = if v["op"] == "history" {
                            json!({"columns": ["time", "co2"], "rows": [[3600 * (db::now_ms() / 3_600_000 - 2), 700]]})
                        } else {
                            Value::Null
                        };
                        ws.send(text(json!({"type": "result", "id": v["id"], "ok": true, "value": value}))).await.unwrap();
                        if v["op"] == "reboot" {
                            // Kept open, or the answer races the close.
                            tokio::time::sleep(Duration::from_millis(200)).await;
                            return set;
                        }
                    }
                    _ => {}
                }
            }
            set
        });
        let (status, _, body) = http(addr, "PUT", "/api/docs/sound", &cookie, r#"{"value":{"alarm":30}}"#).await;
        assert_eq!((status, body.as_str()), (200, r#"{"rev":1}"#));
        let (status, _, body) = http(addr, "PUT", "/api/docs/sound", &cookie, r#"{"value":{"alarm":300}}"#).await;
        assert!(status == 400 && body.contains("/alarm\""), "{body}");
        assert_eq!(http(addr, "POST", "/api/call", &cookie, r#"{"op":"reboot"}"#).await.0, 200);
        assert_eq!(device.await.unwrap()["value"], json!({"alarm": 30}));
        let (_, _, h) = http(addr, "GET", "/api/history?range=24h", &cookie, "").await;
        assert!(h.contains("700"), "{h}");
        assert!(hub.db.events(i64::MAX).unwrap().iter().any(|e| e["kind"] == "call" && e["name"] == "reboot"));

        assert_eq!(http(addr, "POST", "/api/logout", &cookie, "{}").await.0, 204);
        assert_eq!(http(addr, "GET", "/api/me", &cookie, "").await.0, 401);
    }
}
