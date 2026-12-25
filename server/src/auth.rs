//! One password, tried only so often, and a session cookie for it.
use axum::http::{header, HeaderMap};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const COOKIE: &str = "cgs2_session";
/// Wrong tries an address may make, one more each REFILL.
const TRIES: f64 = 6.0;
const REFILL: Duration = Duration::from_secs(60);
const MAX_ADDRESSES: usize = 4096;

/// The same time for any two values: their digests are compared.
pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (Sha256::digest(a), Sha256::digest(b));
    a.iter().zip(b.iter()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

pub fn random() -> Result<String, getrandom::Error> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b)?;
    Ok(b.iter().map(|b| format!("{b:02x}")).collect())
}

/// Tries left by address, and when that was so.
#[derive(Default)]
pub struct Tries(Mutex<HashMap<IpAddr, (f64, Instant)>>);

impl Tries {
    /// Takes a try; or the seconds until there is one.
    pub fn take(&self, ip: IpAddr) -> Result<(), u64> {
        // An IPv6 user has a /64 of addresses.
        let ip = match ip.to_canonical() {
            IpAddr::V6(a) => IpAddr::V6((u128::from(a) & !((1u128 << 64) - 1)).into()),
            v4 => v4,
        };
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let left = |(n, at): (f64, Instant)| (n + at.elapsed().as_secs_f64() / REFILL.as_secs_f64()).min(TRIES);
        if m.len() >= MAX_ADDRESSES {
            m.retain(|_, v| left(*v) < TRIES);
            if m.len() >= MAX_ADDRESSES {
                return Err(REFILL.as_secs());
            }
        }
        let now = m.get(&ip).map_or(TRIES, |v| left(*v));
        if now < 1.0 {
            return Err(((1.0 - now) * REFILL.as_secs_f64()).ceil() as u64);
        }
        m.insert(ip, (now - 1.0, Instant::now()));
        Ok(())
    }

    pub fn forget(&self, ip: IpAddr) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&ip.to_canonical());
    }
}

pub fn token(h: &HeaderMap) -> Option<&str> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE)
        .map(|(_, v)| v)
}

/// The Set-Cookie value; without a token, one that ends the session.
pub fn cookie(token: Option<&str>, path: &str, secure: bool) -> String {
    let age = if token.is_some() { 90 * 86400 } else { 0 };
    let path = if path.is_empty() { "/" } else { path };
    let secure = if secure { "; Secure" } else { "" };
    format!("{COOKIE}={}; Path={path}; Max-Age={age}; HttpOnly; SameSite=Strict{secure}", token.unwrap_or(""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_tries_by_address() {
        let t = Tries::default();
        let ip: IpAddr = "192.0.2.1".parse().unwrap();
        assert!((0..6).all(|_| t.take(ip).is_ok()));
        assert!(t.take(ip).is_err_and(|s| (1..=60).contains(&s)));
        assert!(t.take("::ffff:192.0.2.1".parse().unwrap()).is_err());
        assert!(t.take("192.0.2.2".parse().unwrap()).is_ok());
        t.forget(ip);
        assert!(t.take(ip).is_ok());
    }

    #[test]
    fn finds_its_cookie() {
        let mut h = HeaderMap::new();
        h.insert(header::COOKIE, "a=b; cgs2_session=xyz".parse().unwrap());
        assert_eq!(token(&h), Some("xyz"));
        assert!(same("a", "a") && !same("a", "b"));
    }
}
