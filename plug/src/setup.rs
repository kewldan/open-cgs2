//! What pairing needs besides the plug: its setup code (the 11-digit manual code or the QR
//! code's `MT:` text) and the Wi-Fi network the CGS2 itself uses, read from its own
//! wpa_supplicant configuration so the passphrase never passes through anything else.
use crate::hci::err;
use std::io;

/// The discriminator, full (12 bits) from a QR code or its top 4 bits from a manual code.
#[derive(Debug, PartialEq)]
pub enum Discriminator {
    Full(u16),
    Short(u8),
}

impl Discriminator {
    pub fn matches(&self, d: u16) -> bool {
        match *self {
            Discriminator::Full(f) => f == d,
            Discriminator::Short(s) => (d >> 8) as u8 == s,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Code {
    pub passcode: u32,
    pub discriminator: Discriminator,
}

pub fn parse(text: &str) -> io::Result<Code> {
    let t = text.trim();
    if let Some(qr) = t.strip_prefix("MT:") {
        return qr_code(qr);
    }
    let digits: String = t.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() != 11 && digits.len() != 21 {
        return Err(err("a setup code is 11 digits (or 21), or the QR code's MT:… text"));
    }
    let d: Vec<u32> = digits.bytes().map(|b| (b - b'0') as u32).collect();
    if !verhoeff_ok(&d) {
        return Err(err("the setup code's check digit is wrong: a typo?"));
    }
    let num = |a: usize, b: usize| d[a..b].iter().fold(0, |n, &x| n * 10 + x);
    let (first, chunk2, chunk3) = (d[0], num(1, 6), num(6, 10));
    let passcode = (chunk2 & 0x3FFF) | (chunk3 << 14);
    let short = ((first & 0x3) << 2 | (chunk2 >> 14) & 0x3) as u8;
    Ok(Code { passcode, discriminator: Discriminator::Short(short) })
}

fn qr_code(s: &str) -> io::Result<Code> {
    const CHARS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-.";
    let mut bytes = Vec::new();
    for chunk in s.as_bytes().chunks(5) {
        let mut v: u32 = 0;
        for &c in chunk.iter().rev() {
            let i = CHARS.iter().position(|&x| x == c).ok_or_else(|| err("bad character in the QR code"))?;
            v = v * 38 + i as u32;
        }
        let n = match chunk.len() {
            5 => 3,
            4 => 2,
            2 => 1,
            _ => return Err(err("the QR code text has a bad length")),
        };
        bytes.extend_from_slice(&v.to_le_bytes()[..n]);
    }
    let mut bits: u128 = 0;
    for (i, b) in bytes.iter().take(11).enumerate() {
        bits |= (*b as u128) << (8 * i);
    }
    let field = |at: u32, len: u32| ((bits >> at) & ((1u128 << len) - 1)) as u32;
    Ok(Code { passcode: field(57, 27), discriminator: Discriminator::Full(field(45, 12) as u16) })
}

fn verhoeff_ok(d: &[u32]) -> bool {
    const MUL: [[u8; 10]; 10] = [
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        [1, 2, 3, 4, 0, 6, 7, 8, 9, 5],
        [2, 3, 4, 0, 1, 7, 8, 9, 5, 6],
        [3, 4, 0, 1, 2, 8, 9, 5, 6, 7],
        [4, 0, 1, 2, 3, 9, 5, 6, 7, 8],
        [5, 9, 8, 7, 6, 0, 4, 3, 2, 1],
        [6, 5, 9, 8, 7, 1, 0, 4, 3, 2],
        [7, 6, 5, 9, 8, 2, 1, 0, 4, 3],
        [8, 7, 6, 5, 9, 3, 2, 1, 0, 4],
        [9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
    ];
    const PERM: [[u8; 10]; 8] = [
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        [1, 5, 7, 6, 2, 8, 3, 0, 9, 4],
        [5, 8, 0, 3, 7, 9, 6, 1, 4, 2],
        [8, 9, 1, 6, 0, 4, 3, 5, 2, 7],
        [9, 4, 5, 3, 1, 2, 6, 8, 7, 0],
        [4, 2, 8, 6, 5, 7, 3, 9, 0, 1],
        [2, 7, 9, 3, 8, 0, 6, 4, 1, 5],
        [7, 0, 4, 6, 9, 1, 3, 2, 5, 8],
    ];
    let mut c = 0u8;
    for (i, &x) in d.iter().rev().enumerate() {
        c = MUL[c as usize][PERM[i % 8][x as usize] as usize];
    }
    c == 0
}

fn value(line: &str, key: &str) -> Option<Vec<u8>> {
    let v = line.trim().strip_prefix(key)?.strip_prefix('=')?.trim();
    if let Some(q) = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        return Some(q.as_bytes().to_vec());
    }
    if key == "psk" {
        return Some(v.as_bytes().to_vec()); // a 64-digit hex PSK, which Matter takes as is
    }
    (0..v.len()).step_by(2).map(|i| u8::from_str_radix(v.get(i..i + 2)?, 16).ok()).collect()
}

/// The (SSID, passphrase) of the first protected network the CGS2 knows.
pub fn wifi() -> io::Result<(Vec<u8>, Vec<u8>)> {
    for path in ["/data/cfg/wpa_supplicant.conf", "/userdata/cfg/wpa_supplicant.conf"] {
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        for block in text.split("network=").skip(1) {
            let (mut ssid, mut psk) = (None, None);
            for line in block.lines() {
                ssid = ssid.or_else(|| value(line, "ssid"));
                psk = psk.or_else(|| value(line, "psk"));
            }
            if let (Some(s), Some(p)) = (ssid, psk) {
                return Ok((s, p));
            }
        }
    }
    Err(err("no Wi-Fi network with a password in wpa_supplicant.conf"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_code() {
        // The SDK's test vector: passcode 20202021, discriminator 3840 (short 15).
        let c = parse("3497-011-2332").unwrap();
        assert_eq!(c, Code { passcode: 20202021, discriminator: Discriminator::Short(15) });
        assert!(parse("34970112333").is_err());
    }

    #[test]
    fn qr_code_text() {
        let c = parse("MT:Y.K9042C00KA0648G00").unwrap();
        assert_eq!(c, Code { passcode: 20202021, discriminator: Discriminator::Full(3840) });
    }

    #[test]
    fn wpa_values() {
        assert_eq!(value("  ssid=\"Home\"", "ssid"), Some(b"Home".to_vec()));
        assert_eq!(value("ssid=486f6d65", "ssid"), Some(b"Home".to_vec()));
        assert_eq!(value("psk=\"secret pass\"", "psk"), Some(b"secret pass".to_vec()));
        assert_eq!(value("#psk=\"x\"", "psk"), None);
    }
}
