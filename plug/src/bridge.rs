//! The chip as an ordinary kernel Bluetooth controller: with the stock `bluetooth` and
//! `hci_vhci` modules loaded, `/dev/vhci` registers a virtual controller (hci0) and hands over
//! the H4 packets the kernel sends it; this copies them to the chip's ports and the chip's
//! packets back. BlueZ then works as on any Linux machine. The chip's own kernel driver is not
//! needed, and a stop leaves the chip as `Hci` always does.

use crate::hci::{err, Hci};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::io::AsRawFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn stop(_: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

fn readable(f: &File, ms: i32) -> bool {
    let mut p = libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    unsafe { libc::poll(&mut p, 1, ms) > 0 }
}

pub fn run() -> io::Result<()> {
    unsafe {
        libc::signal(libc::SIGTERM, stop as extern "C" fn(libc::c_int) as libc::sighandler_t);
        libc::signal(libc::SIGINT, stop as extern "C" fn(libc::c_int) as libc::sighandler_t);
        // A closing terminal or adb session is no reason to stop.
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
    }
    let mut hci = Hci::power()?;
    if let Some(addr) = address() {
        // The chip's own command for its address, which otherwise is a placeholder
        // (BC:9A:78:56:34:12) shared by every Seekwave chip.
        let mut le = addr;
        le.reverse();
        match hci.command(0xFC82, &le) {
            Ok(_) => eprintln!("bridge: address {}", addr.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")),
            Err(e) => eprintln!("bridge: address not set: {e}"),
        }
    }
    let (mut cmd, mut data) = hci.ports()?;
    let mut vhci = OpenOptions::new().read(true).write(true).open("/dev/vhci")?;
    // A primary controller, now rather than after the driver's one-second wait.
    vhci.write_all(&[0xFF, 0x00])?;
    let mut buf = vec![0u8; 4096];
    if !readable(&vhci, 3000) {
        return Err(err("/dev/vhci made no controller"));
    }
    let n = vhci.read(&mut buf)?;
    if n < 4 || buf[0] != 0xFF {
        return Err(err("/dev/vhci made no controller"));
    }
    eprintln!("bridge: hci{} is the Seekwave chip", u16::from_le_bytes([buf[2], buf[3]]));

    let mut from_kernel = vhci.try_clone()?;
    let to_chip = thread::spawn(move || -> io::Result<()> {
        let mut buf = vec![0u8; 4096];
        while !STOP.load(Ordering::Relaxed) {
            if !readable(&from_kernel, 200) {
                continue;
            }
            let n = from_kernel.read(&mut buf)?;
            match buf.first() {
                _ if n == 0 => {}
                Some(0x01) => cmd.write_all(&buf[..n])?,
                Some(0x02) | Some(0x03) => data.write_all(&buf[..n])?,
                _ => {}
            }
        }
        Ok(())
    });

    let mut result = Ok(());
    while !STOP.load(Ordering::Relaxed) && !to_chip.is_finished() {
        match hci.recv_h4(Duration::from_millis(200)) {
            Ok(Some(p)) => {
                if let Err(e) = vhci.write_all(&p) {
                    result = Err(e);
                    break;
                }
            }
            Ok(None) => {}
            Err(e) => {
                result = Err(e);
                break;
            }
        }
    }
    STOP.store(true, Ordering::Relaxed);
    if let Ok(Err(e)) = to_chip.join() {
        result = result.and(Err(e));
    }
    // hci0 goes away with the last copy of /dev/vhci, before the chip is powered off.
    drop(vhci);
    drop(hci);
    result
}

/// The Wi-Fi MAC plus one, as Bluetooth addresses usually go next to Wi-Fi's: unique to this
/// CGS2 and the same on every boot.
fn address() -> Option<[u8; 6]> {
    let text = std::fs::read_to_string("/sys/class/net/wlan0/address").ok()?;
    let mut a = [0u8; 6];
    let mut parts = text.trim().split(':');
    for b in a.iter_mut() {
        *b = u8::from_str_radix(parts.next()?, 16).ok()?;
    }
    let n = u64::from_be_bytes([0, 0, a[0], a[1], a[2], a[3], a[4], a[5]]) + 1;
    a.copy_from_slice(&n.to_be_bytes()[2..]);
    Some(a)
}
