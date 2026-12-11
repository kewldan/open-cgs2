//! Matter messages and sessions: the message header, the protocol header of each exchange,
//! AES-CCM for secure sessions, and the message reliability protocol (MRP) over UDP. Over BLE,
//! BTP is reliable already, so MRP is left out there.
use crate::ble::Btp;
use crate::crypto::{open, random, seal};
use crate::hci::err;
use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

pub trait Transport {
    fn send(&mut self, b: &[u8]) -> io::Result<()>;
    fn recv(&mut self, timeout: Duration) -> io::Result<Option<Vec<u8>>>;
    /// Whether messages need MRP's acknowledgements and retransmits.
    fn unreliable(&self) -> bool;
}

impl Transport for Btp {
    fn send(&mut self, b: &[u8]) -> io::Result<()> {
        Btp::send(self, b)
    }
    fn recv(&mut self, timeout: Duration) -> io::Result<Option<Vec<u8>>> {
        Btp::recv(self, timeout)
    }
    fn unreliable(&self) -> bool {
        false
    }
}

pub struct Udp {
    socket: UdpSocket,
}

impl Udp {
    pub fn connect(addr: SocketAddr) -> io::Result<Udp> {
        let socket = UdpSocket::bind(if addr.is_ipv6() { "[::]:0" } else { "0.0.0.0:0" })?;
        socket.connect(addr)?;
        Ok(Udp { socket })
    }
}

impl Transport for Udp {
    fn send(&mut self, b: &[u8]) -> io::Result<()> {
        self.socket.send(b).map(|_| ())
    }
    fn recv(&mut self, timeout: Duration) -> io::Result<Option<Vec<u8>>> {
        self.socket.set_read_timeout(Some(timeout.max(Duration::from_millis(1))))?;
        let mut buf = vec![0u8; 1500];
        match self.socket.recv(&mut buf) {
            Ok(n) => {
                buf.truncate(n);
                Ok(Some(buf))
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut => Ok(None),
            Err(e) => Err(e),
        }
    }
    fn unreliable(&self) -> bool {
        true
    }
}

pub const SECURE_CHANNEL: u16 = 0x0000;
pub const INTERACTION_MODEL: u16 = 0x0001;
const STANDALONE_ACK: u8 = 0x10;
pub const STATUS_REPORT: u8 = 0x40;

/// A received message.
#[derive(Debug)]
pub struct Msg {
    pub protocol: u16,
    pub opcode: u8,
    pub exchange: u16,
    pub payload: Vec<u8>,
}

struct Keys {
    i2r: [u8; 16],
    r2i: [u8; 16],
}

pub struct Session<T: Transport> {
    t: T,
    peer_session: u16,
    keys: Option<Keys>,
    local_node: u64,
    peer_node: u64,
    ephemeral_node: u64,
    counter: u32,
    next_exchange: u16,
    seen: Vec<u32>,
}

impl<T: Transport> Session<T> {
    /// An unsecured session, for PASE and CASE.
    pub fn new(t: T) -> Self {
        Session {
            t,
            peer_session: 0,
            keys: None,
            local_node: 0,
            peer_node: 0,
            ephemeral_node: u64::from_le_bytes(random()),
            counter: u32::from_le_bytes(random()) >> 4 | 1,
            next_exchange: u16::from_le_bytes(random()),
            seen: Vec::new(),
        }
    }

    /// Secures the session with keys from PASE or CASE; `(local, peer)` node IDs are 0 for PASE.
    pub fn secure(&mut self, peer_session: u16, i2r: [u8; 16], r2i: [u8; 16], local: u64, peer: u64) {
        self.peer_session = peer_session;
        self.keys = Some(Keys { i2r, r2i });
        self.local_node = local;
        self.peer_node = peer;
        self.counter = u32::from_le_bytes(random()) >> 4 | 1;
        self.seen.clear();
    }

    pub fn into_transport(self) -> T {
        self.t
    }

    pub fn exchange(&mut self) -> u16 {
        self.next_exchange = self.next_exchange.wrapping_add(1);
        self.next_exchange
    }

    fn encode(&mut self, protocol: u16, opcode: u8, exchange: u16, ack: Option<u32>, payload: &[u8]) -> Vec<u8> {
        self.counter = self.counter.wrapping_add(1);
        let reliable = self.t.unreliable() && opcode != STANDALONE_ACK;
        let mut h = Vec::with_capacity(16);
        let secure = self.keys.is_some();
        h.push(if secure { 0x00 } else { 0x04 });
        h.extend_from_slice(&self.peer_session.to_le_bytes());
        h.push(0x00);
        h.extend_from_slice(&self.counter.to_le_bytes());
        if !secure {
            h.extend_from_slice(&self.ephemeral_node.to_le_bytes());
        }
        let mut p = Vec::with_capacity(payload.len() + 10);
        p.push(0x01 | if ack.is_some() { 0x02 } else { 0 } | if reliable { 0x04 } else { 0 });
        p.push(opcode);
        p.extend_from_slice(&exchange.to_le_bytes());
        p.extend_from_slice(&protocol.to_le_bytes());
        if let Some(a) = ack {
            p.extend_from_slice(&a.to_le_bytes());
        }
        p.extend_from_slice(payload);
        match &self.keys {
            Some(k) => {
                let nonce = nonce(0, self.counter, self.local_node);
                let sealed = seal(&k.i2r, &nonce, &h, &p);
                [h, sealed].concat()
            }
            None => [h, p].concat(),
        }
    }

    /// Parses a message: (message, its counter, whether it asks for an acknowledgement, the
    /// counter it acknowledges).
    fn decode(&self, b: &[u8]) -> Option<(Msg, u32, bool, Option<u32>)> {
        let flags = *b.first()?;
        let session = u16::from_le_bytes(b.get(1..3)?.try_into().ok()?);
        let security = *b.get(3)?;
        let counter = u32::from_le_bytes(b.get(4..8)?.try_into().ok()?);
        let mut i = 8;
        if flags & 0x04 != 0 {
            i += 8;
        }
        i += match flags & 0x03 {
            1 => 8,
            2 => 2,
            _ => 0,
        };
        if security & 0x20 != 0 || security & 0xC0 != 0 {
            return None;
        }
        let (h, rest) = (b.get(..i)?, b.get(i..)?);
        let p = match &self.keys {
            Some(k) => {
                if session == 0 {
                    return None;
                }
                open(&k.r2i, &nonce(security, counter, self.peer_node), h, rest)?
            }
            None => {
                if session != 0 {
                    return None;
                }
                rest.to_vec()
            }
        };
        let x = *p.first()?;
        let opcode = *p.get(1)?;
        let exchange = u16::from_le_bytes(p.get(2..4)?.try_into().ok()?);
        let mut j = 4;
        if x & 0x10 != 0 {
            j += 2;
        }
        let protocol = u16::from_le_bytes(p.get(j..j + 2)?.try_into().ok()?);
        j += 2;
        let acked = if x & 0x02 != 0 {
            let a = u32::from_le_bytes(p.get(j..j + 4)?.try_into().ok()?);
            j += 4;
            Some(a)
        } else {
            None
        };
        if x & 0x08 != 0 {
            let n = u16::from_le_bytes(p.get(j..j + 2)?.try_into().ok()?) as usize;
            j += 2 + n;
        }
        let payload = p.get(j..)?.to_vec();
        Some((Msg { protocol, opcode, exchange, payload }, counter, x & 0x04 != 0, acked))
    }

    /// Sends a message on `exchange` and waits for the device's next one on it, retransmitting
    /// under MRP until it comes.
    pub fn request(&mut self, protocol: u16, opcode: u8, exchange: u16, payload: &[u8], ack: Option<u32>) -> io::Result<(Msg, Option<u32>)> {
        let wire = self.encode(protocol, opcode, exchange, ack, payload);
        self.t.send(&wire)?;
        let mrp = self.t.unreliable();
        let mut tries = 0;
        let mut resend = Instant::now() + Duration::from_millis(if mrp { 1200 } else { 30_000 });
        loop {
            let left = resend.saturating_duration_since(Instant::now());
            match self.t.recv(left)? {
                Some(b) => {
                    let Some((m, counter, wants_ack, _)) = self.decode(&b) else { continue };
                    if wants_ack && mrp {
                        // Acknowledge at once, duplicates too; the reply to it carries no ack.
                        let a = self.encode(SECURE_CHANNEL, STANDALONE_ACK, m.exchange, Some(counter), &[]);
                        self.t.send(&a)?;
                    }
                    if self.seen.contains(&counter) {
                        continue;
                    }
                    self.seen.push(counter);
                    if self.seen.len() > 64 {
                        self.seen.remove(0);
                    }
                    if m.protocol == SECURE_CHANNEL && m.opcode == STANDALONE_ACK || m.exchange != exchange {
                        continue;
                    }
                    return Ok((m, None));
                }
                None => {
                    tries += 1;
                    if !mrp || tries > 5 {
                        return Err(err(format!("no answer to message {protocol:#06x}/{opcode:#04x}")));
                    }
                    self.t.send(&wire)?;
                    resend = Instant::now() + Duration::from_millis(1200 + 600 * tries);
                }
            }
        }
    }

    /// Sends a last message on an exchange without waiting for an answer.
    pub fn send(&mut self, protocol: u16, opcode: u8, exchange: u16, payload: &[u8]) -> io::Result<()> {
        let wire = self.encode(protocol, opcode, exchange, None, payload);
        self.t.send(&wire)?;
        if self.t.unreliable() {
            // Wait briefly for its acknowledgement, resending once.
            let until = Instant::now() + Duration::from_millis(1500);
            let mut resent = false;
            while Instant::now() < until {
                if let Some(b) = self.t.recv(Duration::from_millis(500))? {
                    if let Some((_, _, _, Some(a))) = self.decode(&b) {
                        if a == self.counter {
                            return Ok(());
                        }
                    }
                } else if !resent {
                    self.t.send(&wire)?;
                    resent = true;
                }
            }
        }
        Ok(())
    }
}

fn nonce(security: u8, counter: u32, node: u64) -> [u8; 13] {
    let mut n = [0u8; 13];
    n[0] = security;
    n[1..5].copy_from_slice(&counter.to_le_bytes());
    n[5..].copy_from_slice(&node.to_le_bytes());
    n
}

/// A status report's (general code, protocol ID, protocol code).
pub fn status_report(p: &[u8]) -> Option<(u16, u32, u16)> {
    Some((
        u16::from_le_bytes(p.get(0..2)?.try_into().ok()?),
        u32::from_le_bytes(p.get(2..6)?.try_into().ok()?),
        u16::from_le_bytes(p.get(6..8)?.try_into().ok()?),
    ))
}

pub fn expect(m: &Msg, protocol: u16, opcode: u8, what: &str) -> io::Result<()> {
    if m.protocol == protocol && m.opcode == opcode {
        return Ok(());
    }
    if m.protocol == SECURE_CHANNEL && m.opcode == STATUS_REPORT {
        if let Some((g, p, c)) = status_report(&m.payload) {
            return Err(err(format!("{what} refused: status {g}, protocol {p:#x}, code {c}")));
        }
    }
    Err(err(format!("{what}: unexpected message {:#06x}/{:#04x}", m.protocol, m.opcode)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct Loop(VecDeque<Vec<u8>>, bool);
    impl Transport for Loop {
        fn send(&mut self, b: &[u8]) -> io::Result<()> {
            self.0.push_back(b.to_vec());
            Ok(())
        }
        fn recv(&mut self, _: Duration) -> io::Result<Option<Vec<u8>>> {
            Ok(self.0.pop_front())
        }
        fn unreliable(&self) -> bool {
            self.1
        }
    }

    #[test]
    fn secure_messages_round_trip() {
        let mut a = Session::new(Loop(VecDeque::new(), false));
        a.secure(7, [1; 16], [1; 16], 0, 0);
        let w = a.encode(INTERACTION_MODEL, 0x08, 42, Some(9), b"hello");
        let (m, _, _, acked) = a.decode(&w).unwrap();
        assert_eq!((m.protocol, m.opcode, m.exchange, &m.payload[..], acked), (1, 0x08, 42, &b"hello"[..], Some(9)));
    }
}
