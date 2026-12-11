//! Matter's cryptography: SHA-256, HMAC, HKDF, AES-CCM with 16-byte tags and 13-byte nonces,
//! P-256 ECDH and ECDSA, and the prover's side of SPAKE2+.
use aes::Aes128;
use ccm::aead::{Aead, KeyInit, Payload};
use ccm::consts::{U13, U16};
use ccm::Ccm;
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use p256::elliptic_curve::ops::Reduce;
use p256::elliptic_curve::sec1::{FromEncodedPoint, ToEncodedPoint};
use p256::{AffinePoint, EncodedPoint, FieldBytes, ProjectivePoint, Scalar, U256};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};

pub fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    OsRng.fill_bytes(&mut b);
    b
}

pub fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p);
    }
    h.finalize().into()
}

pub fn hmac(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut m = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("HMAC takes any key");
    m.update(data);
    m.finalize().into_bytes().into()
}

pub fn hkdf<const N: usize>(salt: &[u8], ikm: &[u8], info: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    Hkdf::<Sha256>::new(Some(salt), ikm).expand(info, &mut out).expect("HKDF length");
    out
}

type Aes128Ccm = Ccm<Aes128, U16, U13>;

/// AES-CCM: the ciphertext followed by its 16-byte tag.
pub fn seal(key: &[u8; 16], nonce: &[u8; 13], aad: &[u8], plain: &[u8]) -> Vec<u8> {
    Aes128Ccm::new(key.into()).encrypt(nonce.into(), Payload { msg: plain, aad }).expect("CCM encrypts")
}

pub fn open(key: &[u8; 16], nonce: &[u8; 13], aad: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    Aes128Ccm::new(key.into()).decrypt(nonce.into(), Payload { msg: sealed, aad }).ok()
}

pub fn point(bytes: &[u8]) -> Option<ProjectivePoint> {
    let e = EncodedPoint::from_bytes(bytes).ok()?;
    Option::<AffinePoint>::from(AffinePoint::from_encoded_point(&e)).map(ProjectivePoint::from)
}

pub fn encode(p: &ProjectivePoint) -> [u8; 65] {
    p.to_affine().to_encoded_point(false).as_bytes().try_into().expect("uncompressed point")
}

fn scalar_random() -> Scalar {
    <Scalar as Reduce<U256>>::reduce_bytes(FieldBytes::from_slice(&random::<32>()))
}

/// A big-endian number of any length, modulo the group order.
fn scalar_wide(bytes: &[u8]) -> Scalar {
    let two8 = Scalar::from(256u64);
    bytes.iter().fold(Scalar::ZERO, |acc, &b| acc * two8 + Scalar::from(b as u64))
}

/// A P-256 key pair for ECDH and ECDSA.
pub struct Key(pub p256::SecretKey);

impl Key {
    pub fn generate() -> Key {
        Key(p256::SecretKey::random(&mut OsRng))
    }
    pub fn from_bytes(b: &[u8]) -> Option<Key> {
        p256::SecretKey::from_slice(b).ok().map(Key)
    }
    pub fn to_bytes(&self) -> [u8; 32] {
        self.0.to_bytes().into()
    }
    pub fn public(&self) -> [u8; 65] {
        self.0.public_key().to_encoded_point(false).as_bytes().try_into().expect("uncompressed point")
    }
    /// The shared x coordinate with `peer`'s public key.
    pub fn ecdh(&self, peer: &[u8]) -> Option<[u8; 32]> {
        let pk = p256::PublicKey::from_sec1_bytes(peer).ok()?;
        let s = p256::ecdh::diffie_hellman(self.0.to_nonzero_scalar(), pk.as_affine());
        Some((*s.raw_secret_bytes()).into())
    }
    /// ECDSA with SHA-256 over `msg`, as r || s.
    pub fn sign(&self, msg: &[u8]) -> [u8; 64] {
        use p256::ecdsa::signature::Signer;
        let sig: p256::ecdsa::Signature = p256::ecdsa::SigningKey::from(&self.0).sign(msg);
        sig.to_bytes().into()
    }
}

const M: [u8; 65] = [
    0x04, 0x88, 0x6e, 0x2f, 0x97, 0xac, 0xe4, 0x6e, 0x55, 0xba, 0x9d, 0xd7, 0x24, 0x25, 0x79, 0xf2, 0x99, 0x3b, 0x64, 0xe1,
    0x6e, 0xf3, 0xdc, 0xab, 0x95, 0xaf, 0xd4, 0x97, 0x33, 0x3d, 0x8f, 0xa1, 0x2f, 0x5f, 0xf3, 0x55, 0x16, 0x3e, 0x43, 0xce,
    0x22, 0x4e, 0x0b, 0x0e, 0x65, 0xff, 0x02, 0xac, 0x8e, 0x5c, 0x7b, 0xe0, 0x94, 0x19, 0xc7, 0x85, 0xe0, 0xca, 0x54, 0x7d,
    0x55, 0xa1, 0x2e, 0x2d, 0x20,
];
const N: [u8; 65] = [
    0x04, 0xd8, 0xbb, 0xd6, 0xc6, 0x39, 0xc6, 0x29, 0x37, 0xb0, 0x4d, 0x99, 0x7f, 0x38, 0xc3, 0x77, 0x07, 0x19, 0xc6, 0x29,
    0xd7, 0x01, 0x4d, 0x49, 0xa2, 0x4b, 0x4f, 0x98, 0xba, 0xa1, 0x29, 0x2b, 0x49, 0x07, 0xd6, 0x0a, 0xa6, 0xbf, 0xad, 0xe4,
    0x50, 0x08, 0xa6, 0x36, 0x33, 0x7f, 0x51, 0x68, 0xc6, 0x4d, 0x9b, 0xd3, 0x60, 0x34, 0x80, 0x8c, 0xd5, 0x64, 0x49, 0x0b,
    0x1e, 0x65, 0x6e, 0xdb, 0xe7,
];

/// The commissioner's side of SPAKE2+ (P-256, SHA-256, HKDF, HMAC) with empty identities.
pub struct Spake {
    x: Scalar,
    w0: Scalar,
    w1: Scalar,
    pub pa: [u8; 65],
    context: [u8; 32],
}

/// What PASE gets from SPAKE2+: the confirmation to send and the secret for the session keys.
pub struct SpakeResult {
    pub ca: [u8; 32],
    pub ke: [u8; 16],
}

impl Spake {
    pub fn new(passcode: u32, salt: &[u8], iterations: u32, context: [u8; 32]) -> Spake {
        let mut ws = [0u8; 80];
        pbkdf2::pbkdf2_hmac::<Sha256>(&passcode.to_le_bytes(), salt, iterations, &mut ws);
        let (w0, w1) = (scalar_wide(&ws[..40]), scalar_wide(&ws[40..]));
        let x = scalar_random();
        let pa = encode(&(ProjectivePoint::GENERATOR * x + point(&M).unwrap() * w0));
        Spake { x, w0, w1, pa, context }
    }

    /// Checks the device's pB and cB; `None` means a wrong passcode.
    pub fn finish(&self, pb: &[u8], cb: &[u8]) -> Option<SpakeResult> {
        let y = point(pb)?;
        let base = y - point(&N).unwrap() * self.w0;
        let (z, v) = (encode(&(base * self.x)), encode(&(base * self.w1)));
        let mut tt = Sha256::new();
        let w0: [u8; 32] = self.w0.to_bytes().into();
        for part in [&self.context[..], b"", b"", &M, &N, &self.pa, pb, &z, &v, &w0] {
            tt.update((part.len() as u64).to_le_bytes());
            tt.update(part);
        }
        let kae: [u8; 32] = tt.finalize().into();
        let kc: [u8; 32] = hkdf(&[], &kae[..16], b"ConfirmationKeys");
        if hmac(&kc[16..], &self.pa)[..] != *cb {
            return None;
        }
        Some(SpakeResult { ca: hmac(&kc[..16], pb), ke: kae[16..].try_into().unwrap() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_reduction_matches_plain() {
        let mut b = [0u8; 40];
        b[39] = 7;
        b[38] = 1;
        assert_eq!(scalar_wide(&b), Scalar::from(263u64));
    }

    #[test]
    fn ccm_round_trips() {
        let (k, n) = ([1u8; 16], [2u8; 13]);
        let s = seal(&k, &n, b"aad", b"hello");
        assert_eq!(s.len(), 5 + 16);
        assert_eq!(open(&k, &n, b"aad", &s).unwrap(), b"hello");
        assert!(open(&k, &n, b"bad", &s).is_none());
    }

    #[test]
    fn m_and_n_are_points() {
        assert!(point(&M).is_some() && point(&N).is_some());
    }

    /// A verifier written from the spec's other side agrees with the prover.
    #[test]
    fn spake_agrees_with_a_verifier() {
        let (salt, iter, pin, ctx) = (b"SPAKE2P Key Salt", 1000, 20202021u32, [9u8; 32]);
        let p = Spake::new(pin, salt, iter, ctx);
        let mut ws = [0u8; 80];
        pbkdf2::pbkdf2_hmac::<Sha256>(&pin.to_le_bytes(), salt, iter, &mut ws);
        let (w0, w1) = (scalar_wide(&ws[..40]), scalar_wide(&ws[40..]));
        let l = ProjectivePoint::GENERATOR * w1;
        let y = scalar_random();
        let pb = encode(&(ProjectivePoint::GENERATOR * y + point(&N).unwrap() * w0));
        let xpt = point(&p.pa).unwrap() - point(&M).unwrap() * w0;
        let (z, v) = (encode(&(xpt * y)), encode(&(l * y)));
        let mut tt = Sha256::new();
        let w0b: [u8; 32] = w0.to_bytes().into();
        for part in [&ctx[..], b"", b"", &M, &N, &p.pa, &pb, &z, &v, &w0b] {
            tt.update((part.len() as u64).to_le_bytes());
            tt.update(part);
        }
        let kae: [u8; 32] = tt.finalize().into();
        let kc: [u8; 32] = hkdf(&[], &kae[..16], b"ConfirmationKeys");
        let cb = hmac(&kc[16..], &p.pa);
        let r = p.finish(&pb, &cb).expect("prover accepts");
        assert_eq!(r.ca, hmac(&kc[..16], &pb));
        assert_eq!(r.ke[..], kae[16..]);
        assert!(p.finish(&pb, &[0; 32]).is_none());
    }
}
