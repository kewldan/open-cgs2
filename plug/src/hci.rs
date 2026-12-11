//! Bluetooth without the kernel's (it is built without it): the Seekwave SKW6621 driver offers the
//! controller as character devices. Holding /dev/BTBOOT open powers Bluetooth on, and H4 packets
//! (a type byte, then the HCI packet) go through /dev/BTCMD for commands and events and
//! /dev/BTDATA for ACL data. Each read blocks for one transfer from the chip, so a thread reads
//! each device and hands the packets over.
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::io::AsRawFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const BOOT: &str = "/dev/BTBOOT";
const CMD: &str = "/dev/BTCMD";
const DATA: &str = "/dev/BTDATA";

/// An HCI packet from the controller, without its H4 type byte.
#[derive(Debug)]
pub enum Packet {
    Event(Vec<u8>),
    Acl(Vec<u8>),
}

pub struct Hci {
    boot: Option<File>,
    cmd: File,
    data: File,
    stop: Arc<AtomicBool>,
    readers: Vec<JoinHandle<()>>,
    rx: Receiver<Packet>,
    pending: VecDeque<Packet>,
    /// The controller's LE ACL buffers: the size of one, and how many are free.
    pub acl_len: usize,
    credits: usize,
    /// Whether this took the chip from the bridge, which gets it back on drop.
    paused: bool,
}

/// While this file exists the supervisor leaves the bridge stopped.
const PAUSED: &str = "/run/open-cgs2/bt-paused";

/// Stops `btbridge` if it runs, so that this process can drive the chip itself; true if it did.
fn pause_bridge() -> bool {
    let pids: Vec<i32> = std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse().ok())
        .filter(|pid: &i32| std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| c.trim() == "btbridge"))
        .collect();
    if pids.is_empty() {
        return false;
    }
    let _ = std::fs::write(PAUSED, b"");
    for &pid in &pids {
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
    let until = Instant::now() + Duration::from_secs(5);
    while pids.iter().any(|p| std::path::Path::new(&format!("/proc/{p}")).exists()) && Instant::now() < until {
        thread::sleep(Duration::from_millis(50));
    }
    // Powered on again straight after the bridge powered it off, the chip's firmware crashes and
    // the driver restarts it, Wi-Fi included.
    thread::sleep(Duration::from_secs(3));
    true
}

pub fn err(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::Other, msg.into())
}

/// The H4 packets in one read; a transfer may hold more than one.
fn split(mut buf: &[u8], tx: &Sender<Packet>) {
    while !buf.is_empty() {
        let (packet, len) = match buf[0] {
            0x04 if buf.len() >= 3 => {
                let len = 3 + buf[2] as usize;
                (Packet::Event(buf[1..len.min(buf.len())].to_vec()), len)
            }
            0x02 if buf.len() >= 5 => {
                let len = 5 + u16::from_le_bytes([buf[3], buf[4]]) as usize;
                (Packet::Acl(buf[1..len.min(buf.len())].to_vec()), len)
            }
            _ => return,
        };
        if tx.send(packet).is_err() {
            return;
        }
        buf = &buf[len.min(buf.len())..];
    }
}

fn reader(mut f: File, tx: Sender<Packet>, stop: Arc<AtomicBool>) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut buf = vec![0u8; 4096];
        loop {
            let r = f.read(&mut buf);
            if stop.load(Ordering::Relaxed) {
                return;
            }
            match r {
                Ok(0) => thread::sleep(Duration::from_millis(5)),
                Ok(n) => {
                    if std::env::var_os("PLUG_DEBUG").is_some() {
                        eprintln!("hci < {}", buf[..n.min(64)].iter().map(|b| format!("{b:02x}")).collect::<String>());
                    }
                    split(&buf[..n], &tx)
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted || e.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5))
                }
                Err(e) => {
                    if std::env::var_os("PLUG_DEBUG").is_some() {
                        eprintln!("hci read: {e}");
                    }
                    if tx.send(Packet::Event(Vec::new())).is_err() {
                        return;
                    }
                    thread::sleep(Duration::from_millis(200));
                }
            }
        }
    })
}

impl Hci {
    pub fn open() -> io::Result<Self> {
        let paused = pause_bridge();
        let mut hci = Self::power();
        if let Ok(h) = &mut hci {
            h.paused = paused;
        } else if paused {
            let _ = std::fs::remove_file(PAUSED);
        }
        let mut hci = hci?;
        hci.init()?;
        Ok(hci)
    }

    /// Powers Bluetooth on and waits until the chip answers a reset, leaving the rest of the
    /// setup to whoever drives it (the kernel, through the bridge).
    pub fn power() -> io::Result<Self> {
        let boot = OpenOptions::new().read(true).write(true).open(BOOT)?;
        thread::sleep(Duration::from_millis(500));
        let cmd = OpenOptions::new().read(true).write(true).open(CMD)?;
        let data = OpenOptions::new().read(true).write(true).open(DATA)?;
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let readers = vec![reader(cmd.try_clone()?, tx.clone(), stop.clone()), reader(data.try_clone()?, tx, stop.clone())];
        let mut hci = Hci { boot: Some(boot), cmd, data, stop, readers, rx, pending: VecDeque::new(), acl_len: 27, credits: 1, paused: false };
        // Reset; the chip may still be loading its firmware and miss the first ones.
        let mut tries = 0;
        while let Err(e) = hci.command_within(0x0C03, &[], Duration::from_millis(1500)) {
            tries += 1;
            if tries == 8 {
                return Err(e);
            }
        }
        Ok(hci)
    }

    /// Writable copies of the command and data ports, for a thread that sends while another
    /// receives.
    pub fn ports(&self) -> io::Result<(File, File)> {
        Ok((self.cmd.try_clone()?, self.data.try_clone()?))
    }

    /// The next packet from the chip as H4, with no bookkeeping of ours.
    pub fn recv_h4(&mut self, timeout: Duration) -> io::Result<Option<Vec<u8>>> {
        let p = match self.pending.pop_front() {
            Some(p) => p,
            None => match self.rx.recv_timeout(timeout) {
                Ok(p) => p,
                Err(RecvTimeoutError::Timeout) => return Ok(None),
                Err(RecvTimeoutError::Disconnected) => return Err(err("Bluetooth readers stopped")),
            },
        };
        Ok(match p {
            Packet::Event(e) if e.is_empty() => None,
            Packet::Event(e) => Some([&[0x04u8][..], &e].concat()),
            Packet::Acl(a) => Some([&[0x02u8][..], &a].concat()),
        })
    }

    fn init(&mut self) -> io::Result<()> {
        // Events: the defaults plus LE Meta (bit 61).
        self.command(0x0C01, &0x2000_1FFF_FFFF_FFFFu64.to_le_bytes())?;
        // LE events: connection complete, advertising report, connection update, read remote features,
        // LTK request.
        self.command(0x2001, &0x1Fu64.to_le_bytes())?;
        let b = self.command(0x2002, &[])?; // LE Read Buffer Size
        let (mut len, mut num) = (u16::from_le_bytes([b[1], b[2]]) as usize, b[3] as usize);
        if len == 0 {
            let b = self.command(0x1005, &[])?; // Read Buffer Size
            len = u16::from_le_bytes([b[1], b[2]]) as usize;
            num = u16::from_le_bytes([b[4], b[5]]) as usize;
        }
        self.acl_len = len.max(27);
        self.credits = num.max(1);
        Ok(())
    }

    /// The next packet, waiting up to `timeout`; completed-packet events only return credits.
    pub fn next(&mut self, timeout: Duration) -> io::Result<Option<Packet>> {
        if let Some(p) = self.pending.pop_front() {
            return Ok(Some(p));
        }
        let until = Instant::now() + timeout;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            match self.rx.recv_timeout(left) {
                Ok(Packet::Event(e)) if e.is_empty() => return Err(err("Bluetooth stopped answering")),
                Ok(Packet::Event(e)) if e[0] == 0x13 => self.completed(&e),
                Ok(p) => return Ok(Some(p)),
                Err(RecvTimeoutError::Timeout) => return Ok(None),
                Err(RecvTimeoutError::Disconnected) => return Err(err("Bluetooth readers stopped")),
            }
        }
    }

    fn completed(&mut self, e: &[u8]) {
        let n = e.get(2).copied().unwrap_or(0) as usize;
        for i in 0..n {
            let at = 3 + i * 4 + 2;
            if let Some(c) = e.get(at..at + 2) {
                self.credits += u16::from_le_bytes([c[0], c[1]]) as usize;
            }
        }
    }

    /// Sends a command and returns its Command Complete parameters after the opcode (status
    /// first), or `[0]` for a Command Status of success.
    pub fn command(&mut self, opcode: u16, params: &[u8]) -> io::Result<Vec<u8>> {
        self.command_within(opcode, params, Duration::from_secs(3))
    }

    fn command_within(&mut self, opcode: u16, params: &[u8], wait: Duration) -> io::Result<Vec<u8>> {
        let mut p = vec![0x01, opcode as u8, (opcode >> 8) as u8, params.len() as u8];
        p.extend_from_slice(params);
        self.cmd.write_all(&p)?;
        let until = Instant::now() + wait;
        let mut other = VecDeque::new();
        let result = loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break Err(err(format!("no answer to command {opcode:04x}")));
            }
            let Some(packet) = self.rx_only(left)? else { continue };
            match &packet {
                Packet::Event(e) if e[0] == 0x0E && e.len() >= 6 && u16::from_le_bytes([e[3], e[4]]) == opcode => {
                    break Ok(e[5..].to_vec());
                }
                Packet::Event(e) if e[0] == 0x0F && e.len() >= 6 && u16::from_le_bytes([e[4], e[5]]) == opcode => {
                    break if e[2] == 0 { Ok(vec![0]) } else { Err(err(format!("command {opcode:04x} failed: {:#04x}", e[2]))) };
                }
                _ => other.push_back(packet),
            }
        };
        self.pending.extend(other);
        let r = result?;
        if r.first().is_some_and(|&s| s != 0) {
            return Err(err(format!("command {opcode:04x} failed: {:#04x}", r[0])));
        }
        Ok(r)
    }

    fn rx_only(&mut self, timeout: Duration) -> io::Result<Option<Packet>> {
        match self.rx.recv_timeout(timeout) {
            Ok(Packet::Event(e)) if e.is_empty() => Err(err("Bluetooth stopped answering")),
            Ok(Packet::Event(e)) if e[0] == 0x13 => {
                self.completed(&e);
                Ok(None)
            }
            Ok(p) => Ok(Some(p)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(err("Bluetooth readers stopped")),
        }
    }

    /// Sends an L2CAP frame on `handle`, in as many ACL packets as the controller's buffers need.
    pub fn acl(&mut self, handle: u16, frame: &[u8]) -> io::Result<()> {
        for (i, chunk) in frame.chunks(self.acl_len).enumerate() {
            let until = Instant::now() + Duration::from_secs(5);
            while self.credits == 0 {
                if Instant::now() > until {
                    return Err(err("controller buffers stayed full"));
                }
                if let Some(p) = self.rx_only(Duration::from_millis(50))? {
                    self.pending.push_back(p);
                }
            }
            self.credits -= 1;
            let flags = if i == 0 { 0x0000 } else { 0x1000 };
            let h = handle | flags;
            let mut p = vec![0x02, h as u8, (h >> 8) as u8, chunk.len() as u8, (chunk.len() >> 8) as u8];
            p.extend_from_slice(chunk);
            self.data.write_all(&p)?;
        }
        Ok(())
    }
}

/// Bluetooth must be left as found: the chip only answers again after a clean stop, so the reads
/// blocked in the driver are woken first (its ioctl aborts them), then the data ports closed, and
/// only then the boot port, which powers Bluetooth off.
impl Drop for Hci {
    fn drop(&mut self) {
        let _ = self.command_within(0x0C03, &[], Duration::from_millis(500));
        self.stop.store(true, Ordering::Relaxed);
        let until = Instant::now() + Duration::from_secs(2);
        while self.readers.iter().any(|r| !r.is_finished()) && Instant::now() < until {
            for f in [&self.cmd, &self.data] {
                unsafe { libc::ioctl(f.as_raw_fd(), 0, 0) };
            }
            thread::sleep(Duration::from_millis(20));
        }
        for r in self.readers.drain(..) {
            if r.is_finished() {
                let _ = r.join();
            }
        }
        // The data ports close with the struct's fields; close them here instead, before boot.
        let cmd = std::mem::replace(&mut self.cmd, File::open("/dev/null").expect("/dev/null"));
        let data = std::mem::replace(&mut self.data, File::open("/dev/null").expect("/dev/null"));
        drop((cmd, data));
        thread::sleep(Duration::from_millis(100));
        self.boot.take();
        if self.paused {
            let _ = std::fs::remove_file(PAUSED);
        }
    }
}

/// A Matter device advertising that it can be commissioned.
#[derive(Debug, Clone)]
pub struct Advert {
    pub addr: [u8; 6],
    pub addr_type: u8,
    pub rssi: i8,
    pub discriminator: u16,
    pub vendor: u16,
    pub product: u16,
}

impl Advert {
    pub fn addr_string(&self) -> String {
        self.addr.iter().rev().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
    }
}

/// The Matter service data (UUID 0xFFF6) in an advertisement's AD structures.
fn matter(ad: &[u8]) -> Option<(u16, u16, u16)> {
    let mut i = 0;
    while i + 1 < ad.len() {
        let len = ad[i] as usize;
        if len == 0 || i + 1 + len > ad.len() {
            break;
        }
        let (t, v) = (ad[i + 1], &ad[i + 2..i + 1 + len]);
        if t == 0x16 && v.len() >= 9 && v[0] == 0xF6 && v[1] == 0xFF && v[2] == 0 {
            let disc = u16::from_le_bytes([v[3], v[4]]) & 0x0FFF;
            return Some((disc, u16::from_le_bytes([v[5], v[6]]), u16::from_le_bytes([v[7], v[8]])));
        }
        i += 1 + len;
    }
    None
}

/// Every advertising device seen within `time`: (address, type, rssi, Matter data if any).
pub fn scan(hci: &mut Hci, time: Duration, mut seen: impl FnMut(&[u8; 6], u8, i8, &[u8]) -> bool) -> io::Result<()> {
    // Active, 30 ms in every 60 (Wi-Fi shares the radio), one report per device: the chip's
    // firmware asserts under a flood of repeated reports at full duty.
    hci.command(0x200B, &[1, 0x60, 0x00, 0x30, 0x00, 0, 0])?;
    hci.command(0x200C, &[1, 1])?;
    let until = Instant::now() + time;
    let mut stop = false;
    while !stop && Instant::now() < until {
        let Some(Packet::Event(e)) = hci.next(Duration::from_millis(100))? else { continue };
        if e[0] != 0x3E || e.get(2) != Some(&0x02) {
            continue;
        }
        // LE Advertising Report, one report at a time in practice.
        let r = &e[4..];
        if r.len() < 9 {
            continue;
        }
        let addr: [u8; 6] = r[2..8].try_into().unwrap();
        let len = r[8] as usize;
        let Some(data) = r.get(9..9 + len) else { continue };
        let rssi = r.get(9 + len).map_or(0, |&b| b as i8);
        stop = seen(&addr, r[1], rssi, data);
    }
    hci.command(0x200C, &[0, 0])?;
    Ok(())
}

/// Matter devices open for commissioning, seen within `time`; with `want`, stops at that
/// discriminator.
pub fn find(hci: &mut Hci, time: Duration, want: Option<u16>) -> io::Result<Vec<Advert>> {
    let mut found: Vec<Advert> = Vec::new();
    scan(hci, time, |addr, addr_type, rssi, data| {
        let Some((discriminator, vendor, product)) = matter(data) else { return false };
        if !found.iter().any(|a| a.addr == *addr) {
            found.push(Advert { addr: *addr, addr_type, rssi, discriminator, vendor, product });
        }
        want.is_some_and(|w| w == discriminator)
    })?;
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_matter_service_data() {
        // Flags, then service data: FFF6, opcode 0, discriminator 0xF00 version 0, VID 0xFFF1, PID 0x8000.
        let ad = [2, 1, 6, 11, 0x16, 0xF6, 0xFF, 0, 0x00, 0x0F, 0xF1, 0xFF, 0x00, 0x80, 0];
        assert_eq!(matter(&ad), Some((0xF00, 0xFFF1, 0x8000)));
        assert_eq!(matter(&[2, 1, 6]), None);
    }

    #[test]
    fn splits_transfers() {
        let (tx, rx) = channel();
        split(&[0x04, 0x0e, 0x01, 0x00, 0x02, 0x01, 0x00, 0x01, 0x00, 0xAA], &tx);
        assert!(matches!(rx.try_recv(), Ok(Packet::Event(e)) if e == [0x0e, 0x01, 0x00]));
        assert!(matches!(rx.try_recv(), Ok(Packet::Acl(a)) if a == [0x01, 0x00, 0x01, 0x00, 0xAA]));
    }
}
