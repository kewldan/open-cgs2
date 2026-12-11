//! A BLE link to a device being commissioned: an LE connection, a small GATT client and Matter's
//! BLE transport protocol (BTP) over the Matter service, which writes to characteristic C1 and
//! takes indications on C2.
use crate::hci::{err, Advert, Hci, Packet};
use std::collections::VecDeque;
use std::io;
use std::time::{Duration, Instant};

const MTU: u16 = 247;
/// 18EE2EF5-263D-4559-959F-4F9C429F9D11 (C1) and …12 (C2), little-endian as ATT carries them.
const C1: [u8; 16] = [0x11, 0x9D, 0x9F, 0x42, 0x9C, 0x4F, 0x9F, 0x95, 0x59, 0x45, 0x3D, 0x26, 0xF5, 0x2E, 0xEE, 0x18];
const C2: [u8; 16] = [0x12, 0x9D, 0x9F, 0x42, 0x9C, 0x4F, 0x9F, 0x95, 0x59, 0x45, 0x3D, 0x26, 0xF5, 0x2E, 0xEE, 0x18];

pub struct Link {
    hci: Hci,
    handle: u16,
    frame: Vec<u8>,
    need: usize,
    indications: VecDeque<(u16, Vec<u8>)>,
    responses: VecDeque<Vec<u8>>,
    pub mtu: u16,
}

fn le16(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}

impl Link {
    pub fn connect(mut hci: Hci, a: &Advert) -> io::Result<Link> {
        let mut p = vec![0x60, 0x00, 0x30, 0x00, 0x00, a.addr_type];
        p.extend_from_slice(&a.addr);
        // Own public address; 30–50 ms interval, no latency, 5 s supervision timeout.
        p.extend_from_slice(&[0x00, 0x18, 0x00, 0x28, 0x00, 0x00, 0x00, 0xF4, 0x01, 0x00, 0x00, 0x00, 0x00]);
        hci.command(0x200D, &p)?;
        let until = Instant::now() + Duration::from_secs(15);
        loop {
            if Instant::now() > until {
                let _ = hci.command(0x200E, &[]);
                return Err(err("the plug did not accept the Bluetooth connection"));
            }
            if let Some(Packet::Event(e)) = hci.next(Duration::from_millis(200))? {
                if e[0] == 0x3E && (e[2] == 0x01 || e[2] == 0x0A) {
                    if e[3] != 0 {
                        return Err(err(format!("Bluetooth connection failed: {:#04x}", e[3])));
                    }
                    let handle = le16(&e[4..]) & 0x0FFF;
                    let mut link = Link { hci, handle, frame: Vec::new(), need: 0, indications: VecDeque::new(), responses: VecDeque::new(), mtu: 23 };
                    let r = link.request(&[0x02, MTU as u8, (MTU >> 8) as u8])?;
                    if r[0] == 0x03 {
                        link.mtu = le16(&r[1..]).clamp(23, MTU);
                    }
                    return Ok(link);
                }
            }
        }
    }

    pub fn into_hci(mut self) -> Hci {
        let h = self.handle;
        let _ = self.hci.command(0x0406, &[h as u8, (h >> 8) as u8, 0x13]);
        let until = Instant::now() + Duration::from_secs(2);
        while Instant::now() < until {
            if let Ok(Some(Packet::Event(e))) = self.hci.next(Duration::from_millis(100)) {
                if e[0] == 0x05 {
                    break;
                }
            }
        }
        self.hci
    }

    fn send_l2cap(&mut self, cid: u16, pdu: &[u8]) -> io::Result<()> {
        let mut f = Vec::with_capacity(pdu.len() + 4);
        f.extend_from_slice(&(pdu.len() as u16).to_le_bytes());
        f.extend_from_slice(&cid.to_le_bytes());
        f.extend_from_slice(pdu);
        self.hci.acl(self.handle, &f)
    }

    /// Handles what arrives within `timeout`: ATT responses and indications are queued, requests
    /// from the device answered.
    fn pump(&mut self, timeout: Duration) -> io::Result<()> {
        let Some(packet) = self.hci.next(timeout)? else { return Ok(()) };
        match packet {
            Packet::Event(e) if e[0] == 0x05 && le16(&e[3..]) & 0x0FFF == self.handle => {
                Err(err(format!("the plug dropped the Bluetooth connection ({:#04x})", e[5])))
            }
            Packet::Event(_) => Ok(()),
            Packet::Acl(a) => {
                if a.len() < 4 || le16(&a) & 0x0FFF != self.handle {
                    return Ok(());
                }
                let data = &a[4..];
                if (le16(&a) >> 12) & 3 == 2 {
                    self.frame = data.to_vec();
                    self.need = if data.len() >= 2 { le16(data) as usize + 4 } else { usize::MAX };
                } else {
                    self.frame.extend_from_slice(data);
                }
                if self.frame.len() < self.need || self.frame.len() < 4 {
                    return Ok(());
                }
                let frame = std::mem::take(&mut self.frame);
                let (cid, pdu) = (le16(&frame[2..]), &frame[4..self.need]);
                match cid {
                    4 => self.att(pdu.to_vec()),
                    5 if !pdu.is_empty() => {
                        // Refuse parameter updates and anything else on the signaling channel.
                        let id = pdu.get(1).copied().unwrap_or(0);
                        let answer = if pdu[0] == 0x12 { vec![0x13, id, 2, 0, 1, 0] } else { vec![0x01, id, 2, 0, 0, 0] };
                        self.send_l2cap(5, &answer)
                    }
                    _ => Ok(()),
                }
            }
        }
    }

    fn att(&mut self, pdu: Vec<u8>) -> io::Result<()> {
        let Some(&op) = pdu.first() else { return Ok(()) };
        match op {
            0x1D => {
                self.send_l2cap(4, &[0x1E])?;
                self.indications.push_back((le16(&pdu[1..]), pdu[3..].to_vec()));
            }
            0x1B => self.indications.push_back((le16(&pdu[1..]), pdu[3..].to_vec())),
            0x02 => self.send_l2cap(4, &[0x03, MTU as u8, (MTU >> 8) as u8])?,
            0x04 | 0x06 | 0x08 | 0x0A | 0x0C | 0x0E | 0x10 | 0x12 | 0x16 | 0x18 | 0x20 => {
                let code = if matches!(op, 0x04 | 0x06 | 0x08 | 0x10) { 0x0A } else { 0x06 };
                self.send_l2cap(4, &[0x01, op, 0, 0, code])?;
            }
            0x52 | 0xD2 => {}
            _ => self.responses.push_back(pdu),
        }
        Ok(())
    }

    fn request(&mut self, pdu: &[u8]) -> io::Result<Vec<u8>> {
        self.responses.clear();
        self.send_l2cap(4, pdu)?;
        let until = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(r) = self.responses.pop_front() {
                return Ok(r);
            }
            if Instant::now() > until {
                return Err(err(format!("no GATT answer to {:#04x}", pdu[0])));
            }
            self.pump(Duration::from_millis(100))?;
        }
    }

    fn write(&mut self, handle: u16, value: &[u8]) -> io::Result<()> {
        let mut p = vec![0x12, handle as u8, (handle >> 8) as u8];
        p.extend_from_slice(value);
        let r = self.request(&p)?;
        if r[0] != 0x13 {
            return Err(err(format!("GATT write refused: {:#04x}", r.get(4).copied().unwrap_or(0))));
        }
        Ok(())
    }

    fn indication(&mut self, timeout: Duration) -> io::Result<Option<(u16, Vec<u8>)>> {
        let until = Instant::now() + timeout;
        loop {
            if let Some(i) = self.indications.pop_front() {
                return Ok(Some(i));
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            self.pump(left.min(Duration::from_millis(100)))?;
        }
    }

    /// The Matter service's C1 value handle, C2 value handle and C2's configuration descriptor.
    fn matter_handles(&mut self) -> io::Result<(u16, u16, u16)> {
        let r = self.request(&[0x06, 0x01, 0x00, 0xFF, 0xFF, 0x00, 0x28, 0xF6, 0xFF])?;
        if r[0] != 0x07 || r.len() < 5 {
            return Err(err("the plug has no Matter Bluetooth service"));
        }
        let (start, end) = (le16(&r[1..]), le16(&r[3..]));
        let mut chars: Vec<(u16, [u8; 16])> = Vec::new();
        let mut from = start;
        while from <= end {
            let r = self.request(&[0x08, from as u8, (from >> 8) as u8, end as u8, (end >> 8) as u8, 0x03, 0x28])?;
            if r[0] != 0x09 {
                break;
            }
            let len = r[1] as usize;
            let mut last = from;
            for e in r[2..].chunks(len) {
                if e.len() == 21 {
                    chars.push((le16(&e[3..]), e[5..21].try_into().unwrap()));
                }
                last = le16(e);
            }
            from = last + 1;
        }
        let find = |uuid| chars.iter().find(|c| c.1 == uuid).map(|c| c.0);
        let (c1, c2) = find(C1).zip(find(C2)).ok_or_else(|| err("the Matter service lacks its characteristics"))?;
        // The descriptors after C2's value: its Client Characteristic Configuration (0x2902).
        let next = chars.iter().map(|c| c.0).filter(|&h| h > c2).min().map_or(end, |h| h - 2);
        let r = self.request(&[0x04, (c2 + 1) as u8, ((c2 + 1) >> 8) as u8, next as u8, (next >> 8) as u8])?;
        let mut cccd = c2 + 1;
        if r[0] == 0x05 && r[1] == 0x01 {
            for e in r[2..].chunks(4) {
                if e.len() == 4 && le16(&e[2..]) == 0x2902 {
                    cccd = le16(e);
                }
            }
        }
        Ok((c1, c2, cccd))
    }
}

/// BTP over a link: messages in fragments of an agreed size, each with a sequence number, and
/// acknowledgements within an agreed window.
pub struct Btp {
    link: Link,
    c1: u16,
    c2: u16,
    seg: usize,
    window: u8,
    tx_seq: u8,
    in_flight: u8,
    rx_seq: u8,
    rx_unacked: u8,
    unacked_since: Instant,
    rx_buf: Vec<u8>,
    rx_len: usize,
}

impl Btp {
    pub fn open(mut link: Link) -> io::Result<Btp> {
        let (c1, c2, cccd) = link.matter_handles()?;
        let mtu = link.mtu;
        link.write(c1, &[0x65, 0x6C, 0x04, 0x00, 0x00, 0x00, mtu as u8, (mtu >> 8) as u8, 6])?;
        link.write(cccd, &[0x02, 0x00])?;
        let (_, r) = loop {
            match link.indication(Duration::from_secs(10))? {
                Some((h, v)) if h == c2 && v.len() >= 6 && v[0] == 0x65 && v[1] == 0x6C => break (h, v),
                Some(_) => continue,
                None => return Err(err("the plug did not answer the BTP handshake")),
            }
        };
        if r[2] & 0x0F != 4 {
            return Err(err(format!("the plug speaks BTP version {}", r[2] & 0x0F)));
        }
        let seg = (le16(&r[3..]) as usize).min(mtu as usize - 3).max(20);
        Ok(Btp {
            link,
            c1,
            c2,
            seg,
            window: r[5].clamp(2, 6),
            tx_seq: 0,
            in_flight: 0,
            rx_seq: 0,
            rx_unacked: 1,
            unacked_since: Instant::now(),
            rx_buf: Vec::new(),
            rx_len: 0,
        })
    }

    pub fn close(self) -> Hci {
        self.link.into_hci()
    }

    fn packet(&mut self, flags: u8, len: Option<u16>, payload: &[u8]) -> io::Result<()> {
        let mut p = vec![flags];
        if self.rx_unacked > 0 {
            p[0] |= 0x08;
            p.push(self.rx_seq);
            self.rx_unacked = 0;
        }
        p.push(self.tx_seq);
        if let Some(l) = len {
            p.extend_from_slice(&l.to_le_bytes());
        }
        p.extend_from_slice(payload);
        self.tx_seq = self.tx_seq.wrapping_add(1);
        self.in_flight += 1;
        let c1 = self.c1;
        self.link.write(c1, &p)
    }

    /// Handles one packet from the device, returning a message it completes.
    fn take(&mut self, timeout: Duration) -> io::Result<Option<Vec<u8>>> {
        let Some((h, p)) = self.link.indication(timeout)? else { return Ok(None) };
        if h != self.c2 || p.is_empty() {
            return Ok(None);
        }
        let flags = p[0];
        let mut i = 1;
        if flags & 0x08 != 0 {
            let ack = p[i];
            self.in_flight = self.tx_seq.wrapping_sub(ack).wrapping_sub(1);
            i += 1;
        }
        self.rx_seq = p[i];
        i += 1;
        if self.rx_unacked == 0 {
            self.unacked_since = Instant::now();
        }
        self.rx_unacked += 1;
        if flags & 0x01 != 0 {
            self.rx_len = le16(&p[i..]) as usize;
            self.rx_buf.clear();
            i += 2;
        }
        if flags & 0x07 != 0 {
            self.rx_buf.extend_from_slice(&p[i..]);
        }
        if self.rx_unacked + 1 >= self.window {
            self.packet(0x00, None, &[])?;
        }
        if flags & 0x04 != 0 {
            let msg = std::mem::take(&mut self.rx_buf);
            if msg.len() != self.rx_len {
                return Err(err("BTP message has the wrong length"));
            }
            return Ok(Some(msg));
        }
        Ok(None)
    }

    pub fn send(&mut self, msg: &[u8]) -> io::Result<()> {
        let mut rest = msg;
        let mut first = true;
        while first || !rest.is_empty() {
            let until = Instant::now() + Duration::from_secs(15);
            while self.in_flight + 1 >= self.window {
                if Instant::now() > until {
                    return Err(err("the plug stopped acknowledging"));
                }
                if let Some(m) = self.take(Duration::from_millis(200))? {
                    return Err(err(format!("unexpected message of {} bytes while sending", m.len())));
                }
            }
            let room = self.seg - if first { 5 } else { 3 };
            let (chunk, tail) = rest.split_at(rest.len().min(room));
            let mut flags = if first { 0x01 } else { 0x02 };
            if tail.is_empty() {
                flags |= 0x04;
            }
            self.packet(flags, first.then_some(msg.len() as u16), chunk)?;
            rest = tail;
            first = false;
        }
        Ok(())
    }

    pub fn recv(&mut self, timeout: Duration) -> io::Result<Option<Vec<u8>>> {
        let until = Instant::now() + timeout;
        while Instant::now() < until {
            if let Some(m) = self.take(Duration::from_millis(100))? {
                return Ok(Some(m));
            }
            // Acknowledge a quiet peer before its window closes.
            if self.rx_unacked > 0 && self.unacked_since.elapsed() > Duration::from_millis(800) {
                self.packet(0x00, None, &[])?;
            }
        }
        Ok(None)
    }
}
