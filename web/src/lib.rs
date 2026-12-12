//! What the alarms' page for a phone needs on both ends: the device (panel) and the relay that
//! reaches it from outside its network. A minimal HTTP/1.1 server's request and answer, and the
//! page itself.
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

pub const PAGE: &str = include_str!("page.html");
pub const HTML: &str = "text/html; charset=utf-8";
pub const JSON: &str = "application/json";
const MAX_HEAD: usize = 8 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// A status, a content type and a body.
pub type Answer = (u16, &'static str, String);

/// A request; `key` is the bearer token.
pub struct Request {
    pub method: String,
    pub path: String,
    pub key: String,
    pub body: Vec<u8>,
}

/// One HTTP/1.1 request; None when it is malformed, too large or too slow.
pub fn read_request(s: &mut impl Read, deadline: Instant, max_body: usize) -> Option<Request> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    let mut more = |buf: &mut Vec<u8>| -> Option<()> {
        if Instant::now() >= deadline {
            return None;
        }
        match s.read(&mut chunk) {
            Ok(n) if n > 0 => buf.extend_from_slice(&chunk[..n]),
            _ => return None,
        }
        Some(())
    };
    let end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > MAX_HEAD {
            return None;
        }
        more(&mut buf)?;
    };
    let head = std::str::from_utf8(&buf[..end]).ok()?;
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, path) = (first.next()?.to_string(), first.next()?.split('?').next()?.to_string());
    let (mut key, mut length) = (String::new(), 0usize);
    for (name, value) in lines.filter_map(|l| l.split_once(':')) {
        if name.eq_ignore_ascii_case("authorization") {
            key = value.trim().strip_prefix("Bearer ").unwrap_or("").to_string();
        } else if name.eq_ignore_ascii_case("content-length") {
            length = value.trim().parse().ok().filter(|n| *n <= max_body)?;
        }
    }
    let mut body = buf.split_off(end + 4);
    while body.len() < length {
        more(&mut body)?;
    }
    body.truncate(length);
    Some(Request { method, path, key, body })
}

/// The same time for any wrong key of the right length.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

pub fn error(status: u16, text: &str) -> Answer {
    (status, JSON, format!("{{\"error\":\"{text}\"}}"))
}

/// Reads one request off `s`, sends `answer`'s reply and closes.
pub fn serve(mut s: TcpStream, max_body: usize, answer: impl FnOnce(&Request) -> Answer) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = s.set_write_timeout(Some(REQUEST_TIMEOUT));
    let Some(r) = read_request(&mut s, Instant::now() + REQUEST_TIMEOUT, max_body) else { return };
    let (status, kind, body) = answer(&r);
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    let _ = s.write_all(head.as_bytes()).and_then(|_| s.write_all(body.as_bytes()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Option<Request> {
        read_request(&mut text.as_bytes(), Instant::now() + Duration::from_secs(1), 4096)
    }

    #[test]
    fn reads_requests() {
        let r = parse("POST /api/alarms?x HTTP/1.1\r\nauthorization: Bearer abc\r\nContent-Length: 2\r\n\r\n{}more").unwrap();
        assert_eq!((r.method.as_str(), r.path.as_str(), r.key.as_str(), r.body.as_slice()), ("POST", "/api/alarms", "abc", &b"{}"[..]));
        assert!(parse("GET / HTTP/1.1\r\n").is_none());
        assert!(parse("POST / HTTP/1.1\r\nContent-Length: 99999\r\n\r\n").is_none());
        assert!(parse(&"x".repeat(MAX_HEAD * 2)).is_none());
    }
}
