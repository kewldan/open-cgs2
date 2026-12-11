//! Matter operational certificates: TLV on the wire, signed over the X.509 DER form a device
//! rebuilds from them, so the DER here follows the SDK's conversion byte for byte.
use crate::crypto::{sha256, Key};
use crate::tlv::{structure, Tag, C};

/// A distinguished name attribute: TLV tag 17 node ID, 20 root CA ID, 21 fabric ID.
pub type Dn = Vec<(u8, u64)>;

pub struct Spec {
    pub serial: [u8; 8],
    pub issuer: Dn,
    pub subject: Dn,
    /// Seconds since 2000-01-01; `not_after` 0 means never.
    pub not_before: u32,
    pub not_after: u32,
    pub public: [u8; 65],
    pub ca: bool,
    pub skid: [u8; 20],
    pub akid: [u8; 20],
}

impl Spec {
    fn key_usage(&self) -> u16 {
        // keyCertSign | cRLSign for a CA, digitalSignature otherwise.
        if self.ca {
            0x0060
        } else {
            0x0001
        }
    }
}

fn der(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let n = body.len();
    if n < 0x80 {
        out.push(n as u8);
    } else if n < 0x100 {
        out.extend_from_slice(&[0x81, n as u8]);
    } else {
        out.extend_from_slice(&[0x82, (n >> 8) as u8, n as u8]);
    }
    out.extend_from_slice(body);
    out
}

fn seq(parts: &[Vec<u8>]) -> Vec<u8> {
    der(0x30, &parts.concat())
}

const OID_ECDSA_SHA256: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x04, 0x03, 0x02];
const OID_EC_PUBLIC_KEY: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x02, 0x01];
const OID_P256: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x03, 0x01, 0x07];

fn name(dn: &Dn) -> Vec<u8> {
    let rdns: Vec<Vec<u8>> = dn
        .iter()
        .map(|&(tag, v)| {
            // 1.3.6.1.4.1.37244.1.(tag - 16); 64-bit IDs as 16 uppercase hex digits.
            let oid = [0x2B, 0x06, 0x01, 0x04, 0x01, 0x82, 0xA2, 0x7C, 0x01, tag - 16];
            der(0x31, &seq(&[der(0x06, &oid), der(0x0C, format!("{v:016X}").as_bytes())]))
        })
        .collect();
    seq(&rdns)
}

/// (year, month, day, hour, minute, second) of seconds since 2000-01-01.
fn civil(t: u32) -> (u32, u32, u32, u32, u32, u32) {
    let days = (t / 86400) as i64 + 10957; // days since 1970-01-01
    let secs = t % 86400;
    // Howard Hinnant's civil_from_days.
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y as u32, m as u32, d as u32, secs / 3600, secs / 60 % 60, secs % 60)
}

fn time(t: u32) -> Vec<u8> {
    let (y, mo, d, h, mi, s) = if t == 0 { (9999, 12, 31, 23, 59, 59) } else { civil(t) };
    if y >= 2050 {
        der(0x18, format!("{y:04}{mo:02}{d:02}{h:02}{mi:02}{s:02}Z").as_bytes())
    } else {
        der(0x17, format!("{:02}{mo:02}{d:02}{h:02}{mi:02}{s:02}Z", y % 100).as_bytes())
    }
}

fn bit_string(v: u16) -> Vec<u8> {
    if v == 0 {
        return der(0x03, &[0]);
    }
    let high = 15 - v.leading_zeros() as usize;
    let bytes = high / 8 + 1;
    let mut out = vec![(bytes * 8 - 1 - high) as u8];
    for i in 0..bytes {
        out.push(((v >> (8 * i)) as u8).reverse_bits());
    }
    der(0x03, &out)
}

fn extension(oid: &[u8], critical: bool, value: Vec<u8>) -> Vec<u8> {
    let mut parts = vec![der(0x06, oid)];
    if critical {
        parts.push(vec![0x01, 0x01, 0xFF]);
    }
    parts.push(der(0x04, &value));
    seq(&parts)
}

/// The DER TBSCertificate the signature covers.
pub fn tbs(s: &Spec) -> Vec<u8> {
    let mut exts = vec![
        extension(&[0x55, 0x1D, 0x13], true, seq(&if s.ca { vec![vec![0x01, 0x01, 0xFF]] } else { vec![] })),
        extension(&[0x55, 0x1D, 0x0F], true, bit_string(s.key_usage())),
    ];
    if !s.ca {
        // clientAuth, serverAuth.
        exts.push(extension(
            &[0x55, 0x1D, 0x25],
            true,
            seq(&[
                der(0x06, &[0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x02]),
                der(0x06, &[0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01]),
            ]),
        ));
    }
    exts.push(extension(&[0x55, 0x1D, 0x0E], false, der(0x04, &s.skid)));
    exts.push(extension(&[0x55, 0x1D, 0x23], false, seq(&[der(0x80, &s.akid)])));
    seq(&[
        der(0xA0, &[0x02, 0x01, 0x02]),
        der(0x02, &s.serial),
        seq(&[der(0x06, OID_ECDSA_SHA256)]),
        name(&s.issuer),
        seq(&[time(s.not_before), time(s.not_after)]),
        name(&s.subject),
        seq(&[seq(&[der(0x06, OID_EC_PUBLIC_KEY), der(0x06, OID_P256)]), der(0x03, &[&[0u8][..], &s.public].concat())]),
        der(0xA3, &seq(&exts)),
    ])
}

/// The certificate in Matter TLV, signed by `issuer`.
pub fn make(s: &Spec, issuer: &Key) -> Vec<u8> {
    let sig = issuer.sign(&tbs(s));
    structure(|w| {
        w.bytes(C(1), &s.serial).u(C(2), 1);
        w.list(C(3), |w| {
            for &(t, v) in &s.issuer {
                w.u(C(t), v);
            }
        });
        w.u(C(4), s.not_before as u64).u(C(5), s.not_after as u64);
        w.list(C(6), |w| {
            for &(t, v) in &s.subject {
                w.u(C(t), v);
            }
        });
        w.u(C(7), 1).u(C(8), 1).bytes(C(9), &s.public);
        w.list(C(10), |w| {
            w.st(C(1), |w| {
                w.boolean(C(1), s.ca);
            });
            w.u(C(2), s.key_usage() as u64);
            if !s.ca {
                w.array(C(3), |w| {
                    w.u(Tag::Anon, 2).u(Tag::Anon, 1);
                });
            }
            w.bytes(C(4), &s.skid).bytes(C(5), &s.akid);
        });
        w.bytes(C(11), &sig);
    })
}

/// A key identifier: the first 20 bytes of the public key's SHA-256.
pub fn key_id(public: &[u8; 65]) -> [u8; 20] {
    sha256(&[public])[..20].try_into().unwrap()
}

/// A serial number: positive, without a leading zero byte.
pub fn serial() -> [u8; 8] {
    let mut s: [u8; 8] = crate::crypto::random();
    s[0] = (s[0] & 0x7F) | 0x01;
    s
}

/// The uncompressed public key in a PKCS#10 request, found by its BIT STRING header.
pub fn csr_public_key(csr: &[u8]) -> Option<[u8; 65]> {
    let at = csr.windows(4).position(|w| w == [0x03, 0x42, 0x00, 0x04])?;
    csr.get(at + 3..at + 3 + 65)?.try_into().ok()
}

/// 2025-01-01 in seconds since 2000-01-01.
pub const NOT_BEFORE: u32 = 9132 * 86400;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(civil(NOT_BEFORE), (2025, 1, 1, 0, 0, 0));
        assert_eq!(civil(0), (2000, 1, 1, 0, 0, 0));
        assert_eq!(time(NOT_BEFORE), der(0x17, b"250101000000Z"));
        assert_eq!(time(0), der(0x18, b"99991231235959Z"));
    }

    #[test]
    fn key_usage_bits() {
        assert_eq!(bit_string(0x0060), vec![0x03, 0x02, 0x01, 0x06]);
        assert_eq!(bit_string(0x0001), vec![0x03, 0x02, 0x07, 0x80]);
    }

    #[test]
    fn signature_verifies_over_tbs() {
        use p256::ecdsa::signature::Verifier;
        let k = Key::generate();
        let s = Spec {
            serial: serial(),
            issuer: vec![(20, 1)],
            subject: vec![(20, 1)],
            not_before: NOT_BEFORE,
            not_after: 0,
            public: k.public(),
            ca: true,
            skid: key_id(&k.public()),
            akid: key_id(&k.public()),
        };
        let cert = crate::tlv::decode(&make(&s, &k)).unwrap();
        let sig = p256::ecdsa::Signature::from_slice(cert.b(11).unwrap()).unwrap();
        let vk = p256::ecdsa::VerifyingKey::from_sec1_bytes(&k.public()).unwrap();
        assert!(vk.verify(&tbs(&s), &sig).is_ok());
    }
}
