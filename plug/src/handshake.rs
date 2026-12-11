//! Session establishment: PASE (SPAKE2+ with the setup passcode, for commissioning) and CASE
//! (with operational certificates, for everything after).
use crate::crypto::{hkdf, hmac, random, seal, open, sha256, Key, Spake};
use crate::fabric::Fabric;
use crate::hci::err;
use crate::session::{expect, status_report, Session, Transport, SECURE_CHANNEL, STATUS_REPORT};
use crate::tlv::{decode, structure, C};
use std::io;

fn local_session_id() -> u16 {
    u16::from_le_bytes(random()).max(1)
}

fn finished<T: Transport>(m: &crate::session::Msg, what: &str) -> io::Result<()> {
    expect(m, SECURE_CHANNEL, STATUS_REPORT, what)?;
    match status_report(&m.payload) {
        Some((0, 0, 0)) => Ok(()),
        Some((g, p, c)) => Err(err(format!("{what} failed: status {g}, protocol {p:#x}, code {c}"))),
        None => Err(err(format!("{what}: bad status report"))),
    }
}

pub fn pase<T: Transport>(s: &mut Session<T>, passcode: u32) -> io::Result<()> {
    let exchange = s.exchange();
    let initiator_random: [u8; 32] = random();
    let req = structure(|w| {
        w.bytes(C(1), &initiator_random).u(C(2), local_session_id() as u64).u(C(3), 0).boolean(C(4), false);
    });
    let (m, _) = s.request(SECURE_CHANNEL, 0x20, exchange, &req, None)?;
    expect(&m, SECURE_CHANNEL, 0x21, "PBKDF parameters")?;
    let resp = decode(&m.payload).map_err(err)?;
    let peer_session = resp.u(3).ok_or_else(|| err("no responder session ID"))? as u16;
    let params = resp.get(4).ok_or_else(|| err("no PBKDF parameters"))?;
    let iterations = params.u(1).ok_or_else(|| err("no PBKDF iterations"))? as u32;
    let salt = params.b(2).ok_or_else(|| err("no PBKDF salt"))?;
    let context = sha256(&[b"CHIP PAKE V1 Commissioning", &req, &m.payload]);
    let spake = Spake::new(passcode, salt, iterations, context);

    let (m, _) = s.request(SECURE_CHANNEL, 0x22, exchange, &structure(|w| {
        w.bytes(C(1), &spake.pa);
    }), None)?;
    expect(&m, SECURE_CHANNEL, 0x23, "PASE")?;
    let p2 = decode(&m.payload).map_err(err)?;
    let (pb, cb) = p2.b(1).zip(p2.b(2)).ok_or_else(|| err("bad Pake2"))?;
    let r = spake.finish(pb, cb).ok_or_else(|| err("wrong setup code"))?;

    let (m, _) = s.request(SECURE_CHANNEL, 0x24, exchange, &structure(|w| {
        w.bytes(C(1), &r.ca);
    }), None)?;
    finished::<T>(&m, "PASE")?;
    let keys: [u8; 48] = hkdf(&[], &r.ke, b"SessionKeys");
    s.secure(peer_session, keys[..16].try_into().unwrap(), keys[16..32].try_into().unwrap(), 0, 0);
    Ok(())
}

pub fn case<T: Transport>(s: &mut Session<T>, f: &Fabric, peer_node: u64) -> io::Result<()> {
    let exchange = s.exchange();
    let ipk = f.operational_ipk();
    let eph = Key::generate();
    let eph_pub = eph.public();
    let initiator_random: [u8; 32] = random();
    let mut dest = initiator_random.to_vec();
    dest.extend_from_slice(&f.root_public());
    dest.extend_from_slice(&f.fabric_id.to_le_bytes());
    dest.extend_from_slice(&peer_node.to_le_bytes());
    let sigma1 = structure(|w| {
        w.bytes(C(1), &initiator_random)
            .u(C(2), local_session_id() as u64)
            .bytes(C(3), &hmac(&ipk, &dest))
            .bytes(C(4), &eph_pub);
    });
    let (m, _) = s.request(SECURE_CHANNEL, 0x30, exchange, &sigma1, None)?;
    expect(&m, SECURE_CHANNEL, 0x31, "CASE")?;
    let sigma2 = m.payload;
    let s2 = decode(&sigma2).map_err(err)?;
    let responder_random = s2.b(1).ok_or_else(|| err("bad Sigma2"))?;
    let peer_session = s2.u(2).ok_or_else(|| err("bad Sigma2"))? as u16;
    let peer_eph = s2.b(3).ok_or_else(|| err("bad Sigma2"))?;
    let encrypted2 = s2.b(4).ok_or_else(|| err("bad Sigma2"))?;
    let shared = eph.ecdh(peer_eph).ok_or_else(|| err("bad CASE key"))?;

    let salt2 = [&ipk[..], responder_random, peer_eph, &sha256(&[&sigma1])].concat();
    let s2k: [u8; 16] = hkdf(&salt2, &shared, b"Sigma2");
    let tbe2 = open(&s2k, b"NCASE_Sigma2N", &[], encrypted2).ok_or_else(|| err("Sigma2 does not decrypt: wrong fabric"))?;
    let tbe2 = decode(&tbe2).map_err(err)?;
    let peer_noc = tbe2.b(1).ok_or_else(|| err("Sigma2 has no certificate"))?;
    let signature = tbe2.b(3).ok_or_else(|| err("Sigma2 has no signature"))?;
    let tbs2 = structure(|w| {
        w.bytes(C(1), peer_noc);
        if let Some(icac) = tbe2.b(2) {
            w.bytes(C(2), icac);
        }
        w.bytes(C(3), peer_eph).bytes(C(4), &eph_pub);
    });
    verify(peer_noc, &tbs2, signature)?;

    let tbs3 = structure(|w| {
        w.bytes(C(1), &f.controller_noc).bytes(C(3), &eph_pub).bytes(C(4), peer_eph);
    });
    let tbe3 = structure(|w| {
        w.bytes(C(1), &f.controller_noc).bytes(C(3), &f.controller_key().sign(&tbs3));
    });
    let salt3 = [&ipk[..], &sha256(&[&sigma1, &sigma2])].concat();
    let s3k: [u8; 16] = hkdf(&salt3, &shared, b"Sigma3");
    let sigma3 = structure(|w| {
        w.bytes(C(1), &seal(&s3k, b"NCASE_Sigma3N", &[], &tbe3));
    });
    let (m, _) = s.request(SECURE_CHANNEL, 0x32, exchange, &sigma3, None)?;
    finished::<T>(&m, "CASE")?;
    let salt = [&ipk[..], &sha256(&[&sigma1, &sigma2, &sigma3])].concat();
    let keys: [u8; 48] = hkdf(&salt, &shared, b"SessionKeys");
    s.secure(peer_session, keys[..16].try_into().unwrap(), keys[16..32].try_into().unwrap(), f.controller_node, peer_node);
    Ok(())
}

/// Checks the device's CASE signature with the public key in its certificate.
fn verify(noc: &[u8], tbs: &[u8], signature: &[u8]) -> io::Result<()> {
    use p256::ecdsa::signature::Verifier;
    let cert = decode(noc).map_err(err)?;
    let key = cert.b(9).and_then(|k| p256::ecdsa::VerifyingKey::from_sec1_bytes(k).ok());
    let sig = p256::ecdsa::Signature::from_slice(signature).ok();
    match key.zip(sig) {
        Some((k, s)) if k.verify(tbs, &s).is_ok() => Ok(()),
        _ => Err(err("the plug's CASE signature does not verify")),
    }
}
