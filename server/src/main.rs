//! The control panel's server (docs/panel.md): it keeps the device's settings, passes them to it
//! over the WebSocket the device calls in on, and serves the dashboard.
//!
//! PANEL_PASSWORD and DEVICE_TOKEN are required. Optional: LISTEN (0.0.0.0:8080), DATA (panel.db),
//! STATIC (the dashboard's files, dashboard/out), BASE_PATH (as the dashboard was built with) and
//! PUBLIC_URL (https://HOST/PATH, for Spotify's sign-in).
mod api;
mod auth;
mod db;
mod docs;
mod hub;
mod spotify;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

fn env(name: &str, default: &str) -> String {
    std::env::var(name).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| default.into())
}

fn secret(name: &str, min: usize) -> Result<String, String> {
    let v = env(name, "");
    if v.chars().count() < min {
        return Err(format!("{name} must be at least {min} characters"));
    }
    Ok(v)
}

async fn run() -> Result<(), String> {
    let base = env("BASE_PATH", "").trim_end_matches('/').to_string();
    if !base.is_empty() && !base.starts_with('/') {
        return Err("BASE_PATH must start with a slash".into());
    }
    let data = env("DATA", "panel.db");
    let hub = Arc::new(db::Db::open(&data).and_then(hub::Hub::new).map_err(|e| format!("{data}: {e}"))?);
    let app = api::App {
        hub: hub.clone(),
        password: secret("PANEL_PASSWORD", 10)?,
        device_token: secret("DEVICE_TOKEN", 32)?,
        base,
        public_url: env("PUBLIC_URL", "").trim_end_matches('/').into(),
        files: env("STATIC", "dashboard/out").into(),
        tries: Default::default(),
        spotify: Default::default(),
    };
    let listen = env("LISTEN", "0.0.0.0:8080");
    let listener = tokio::net::TcpListener::bind(&listen).await.map_err(|e| format!("{listen}: {e}"))?;
    println!("listening on {listen}");
    let minutes = hub.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(60));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            let hub = minutes.clone();
            let _ = tokio::task::spawn_blocking(move || hub.sample()).await;
        }
    });
    let service = axum::ServiceExt::<axum::extract::Request>::into_make_service_with_connect_info::<SocketAddr>(api::service(app));
    // Not a graceful stop: the WebSockets would hold it up, and both ends come back by themselves.
    tokio::select! {
        r = axum::serve(listener, service) => r.map_err(|e| e.to_string())?,
        _ = stop() => {}
    }
    hub.keep();
    Ok(())
}

async fn stop() {
    let term = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => drop(s.recv().await),
            Err(_) => std::future::pending().await,
        }
    };
    tokio::select! {
        _ = term => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    match run().await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}
