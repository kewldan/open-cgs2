//! The sign-in to Spotify: the browser goes there and comes back with a code, which gets the
//! refresh token the device plays with. The app's redirect URI is PUBLIC_URL/api/spotify/callback.
use serde_json::Value;
use std::time::Duration;

const AUTHORIZE: &str = "https://accounts.spotify.com/authorize";
const TOKEN: &str = "https://accounts.spotify.com/api/token";
const SCOPES: &str = "user-read-currently-playing user-read-playback-state user-modify-playback-state";

pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

pub fn authorize(client_id: &str, redirect: &str, state: &str) -> String {
    format!(
        "{AUTHORIZE}?response_type=code&client_id={}&scope={}&redirect_uri={}&state={}",
        encode(client_id),
        encode(SCOPES),
        encode(redirect),
        encode(state)
    )
}

/// The refresh token for `code`. Blocks.
pub fn exchange(client_id: &str, secret: &str, redirect: &str, code: &str) -> Result<String, String> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).build().into();
    let mut r = agent
        .post(TOKEN)
        .send_form([
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect),
            ("client_id", client_id),
            ("client_secret", secret),
        ])
        .map_err(|e| e.to_string())?;
    let v: Value = r.body_mut().read_json().map_err(|e| e.to_string())?;
    v["refresh_token"].as_str().map(String::from).ok_or_else(|| "no refresh token in Spotify's answer".into())
}
