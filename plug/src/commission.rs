//! Commissioning from scratch: find the plug over Bluetooth, PASE with its setup code, give it our
//! fabric's certificates and our Wi-Fi, then meet it on the network over CASE and finish.
use crate::ble::{Btp, Link};
use crate::fabric::{Fabric, Plug, PLUG_NODE};
use crate::handshake::{case, pase};
use crate::hci::{self, err, Hci};
use crate::im::{invoke, read, read_many};
use crate::session::{Session, Transport, Udp};
use crate::setup::{self, Code};
use crate::tlv::{decode, C, V};
use crate::{crypto, mdns, say};
use std::io;
use std::net::SocketAddr;
use std::time::Duration;

const GENERAL_COMMISSIONING: u32 = 0x0030;
const NETWORK_COMMISSIONING: u32 = 0x0031;
const OPERATIONAL_CREDENTIALS: u32 = 0x003E;
const DESCRIPTOR: u32 = 0x001D;
const BASIC_INFORMATION: u32 = 0x0028;
pub const ON_OFF: u32 = 0x0006;

fn code_of(v: &V, tag: u8) -> u64 {
    v.u(tag).unwrap_or(0)
}

pub fn pair(code: &Code) -> io::Result<()> {
    let (ssid, passphrase) = setup::wifi()?;
    let mut hci = Hci::open()?;
    say("Looking for the plug over Bluetooth…");
    let advert = hci::find(&mut hci, Duration::from_secs(30), None)?
        .into_iter()
        .filter(|a| code.discriminator.matches(a.discriminator))
        .max_by_key(|a| a.rssi)
        .ok_or_else(|| err("no plug waiting to be paired nearby: is it in pairing mode?"))?;
    say(&format!("Found {} (vendor {:#06x}, product {:#06x}), connecting…", advert.addr_string(), advert.vendor, advert.product));
    let link = Link::connect(hci, &advert)?;
    let btp = Btp::open(link)?;
    let mut s = Session::new(btp);
    pase(&mut s, code.passcode)?;
    say("Setup code accepted");
    let fabric = credentials(&mut s)?;
    say("Certificates installed, sending Wi-Fi…");

    let r = invoke(&mut s, 0, NETWORK_COMMISSIONING, 0x02, |w| {
        w.bytes(C(0), &ssid).bytes(C(1), &passphrase).u(C(2), 3);
    })?;
    if code_of(&r, 0) != 0 {
        return Err(err(format!("the plug refused the Wi-Fi network ({})", code_of(&r, 0))));
    }
    match invoke(&mut s, 0, NETWORK_COMMISSIONING, 0x06, |w| {
        w.bytes(C(0), &ssid).u(C(1), 4);
    }) {
        Ok(r) if code_of(&r, 0) != 0 => return Err(err(format!("the plug could not join the Wi-Fi ({})", code_of(&r, 0)))),
        Ok(_) => say("The plug joined the Wi-Fi"),
        // A plug that can't keep Bluetooth while joining drops it instead of answering.
        Err(e) => say(&format!("No answer over Bluetooth ({e}); looking for the plug on Wi-Fi")),
    }
    drop(s.into_transport().close());
    let (addr, s) = connect(&fabric, PLUG_NODE, None, Duration::from_secs(90))?;
    finish(fabric, addr, s)
}

/// Commissions a device already on the network at `addr`, for testing against a simulated one.
pub fn pair_ip(addr: SocketAddr, code: &Code) -> io::Result<()> {
    let mut s = Session::new(Udp::connect(addr)?);
    pase(&mut s, code.passcode)?;
    say("Setup code accepted");
    let fabric = credentials(&mut s)?;
    say("Certificates installed");
    drop(s);
    let s = case_at(&fabric, PLUG_NODE, addr)?;
    finish(fabric, addr, s)
}

/// Arms the fail-safe and installs our fabric: root certificate, the device's own certificate.
fn credentials<T: Transport>(s: &mut Session<T>) -> io::Result<Fabric> {
    let fabric = Fabric::create();
    let r = invoke(s, 0, GENERAL_COMMISSIONING, 0x00, |w| {
        w.u(C(0), 180).u(C(1), 1);
    })?;
    if code_of(&r, 0) != 0 {
        return Err(err(format!("the plug would not arm its fail-safe ({})", code_of(&r, 0))));
    }
    // Indoor and outdoor, country unknown; a plug that only allows one of them refuses this,
    // which is no reason to stop.
    for location in [2, 0] {
        match invoke(s, 0, GENERAL_COMMISSIONING, 0x02, |w| {
            w.u(C(0), location).text(C(1), "XX").u(C(2), 2);
        }) {
            Ok(r) if code_of(&r, 0) == 0 => break,
            _ => {}
        }
    }
    let nonce: [u8; 32] = crypto::random();
    let r = invoke(s, 0, OPERATIONAL_CREDENTIALS, 0x04, |w| {
        w.bytes(C(0), &nonce);
    })?;
    let elements = decode(r.b(0).ok_or_else(|| err("no CSR from the plug"))?).map_err(err)?;
    let csr = elements.b(1).ok_or_else(|| err("no CSR from the plug"))?;
    if elements.b(2) != Some(&nonce[..]) {
        return Err(err("the plug's CSR answers another request"));
    }
    let plug_key = crate::cert::csr_public_key(csr).ok_or_else(|| err("can't read the plug's key"))?;
    let noc = fabric.issue(&plug_key, PLUG_NODE);
    invoke(s, 0, OPERATIONAL_CREDENTIALS, 0x0B, |w| {
        w.bytes(C(0), &fabric.root_cert);
    })?;
    let r = invoke(s, 0, OPERATIONAL_CREDENTIALS, 0x06, |w| {
        w.bytes(C(0), &noc).bytes(C(2), &fabric.ipk).u(C(3), fabric.controller_node).u(C(4), 0xFFF1);
    })?;
    if code_of(&r, 0) != 0 {
        return Err(err(format!("the plug refused its certificate ({})", code_of(&r, 0))));
    }
    Ok(fabric)
}

/// Over CASE: completes commissioning, finds the switch and saves the plug.
fn finish(mut fabric: Fabric, addr: SocketAddr, mut s: Session<Udp>) -> io::Result<()> {
    let r = invoke(&mut s, 0, GENERAL_COMMISSIONING, 0x04, |_| {})?;
    if code_of(&r, 0) != 0 {
        return Err(err(format!("the plug did not finish commissioning ({})", code_of(&r, 0))));
    }
    let endpoint = on_off_endpoint(&mut s).unwrap_or(1);
    let name = read(&mut s, 0, BASIC_INFORMATION, 0x0003).ok().and_then(|v| v.text().map(str::to_string)).unwrap_or_else(|| "Plug".into());
    fabric.plug = Some(Plug { node: PLUG_NODE, endpoint, addr: addr.to_string(), name: name.clone() });
    fabric.save()?;
    say(&format!("Paired: {name} at {addr}, switch on endpoint {endpoint}"));
    Ok(())
}

/// The first endpoint with an On/Off cluster.
fn on_off_endpoint<T: Transport>(s: &mut Session<T>) -> Option<u16> {
    let parts = read(s, 0, DESCRIPTOR, 0x0003).ok()?;
    for (_, ep) in parts.items() {
        let ep = ep.uint()? as u16;
        let servers = read(s, ep, DESCRIPTOR, 0x0001).ok()?;
        if servers.items().iter().any(|(_, c)| c.uint() == Some(ON_OFF as u64)) {
            return Some(ep);
        }
    }
    None
}

/// A CASE session with `node`, trying its last address first, then asking mDNS.
pub fn connect(f: &Fabric, node: u64, last: Option<&str>, search: Duration) -> io::Result<(SocketAddr, Session<Udp>)> {
    let mut tried = Vec::new();
    if let Some(a) = last.and_then(|a| a.parse::<SocketAddr>().ok()) {
        if let Ok(s) = case_at(f, node, a) {
            return Ok((a, s));
        }
        tried.push(a);
    }
    let instance = f.instance(node);
    let deadline = std::time::Instant::now() + search;
    let mut last_err = err("the plug did not appear on the network");
    while std::time::Instant::now() < deadline {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        let Ok(addrs) = mdns::resolve(&instance, left.min(Duration::from_secs(10))) else { continue };
        for a in addrs {
            match case_at(f, node, a) {
                Ok(s) => return Ok((a, s)),
                Err(e) => last_err = e,
            }
        }
    }
    Err(last_err)
}

fn case_at(f: &Fabric, node: u64, a: SocketAddr) -> io::Result<Session<Udp>> {
    let mut s = Session::new(Udp::connect(a)?);
    case(&mut s, f, node)?;
    Ok(s)
}

/// Turns the plug on (`Some(true)`), off or over (`None`), returning whether it is now on.
pub fn switch<T: Transport>(s: &mut Session<T>, endpoint: u16, to: Option<bool>) -> io::Result<bool> {
    let command = match to {
        Some(false) => 0x00,
        Some(true) => 0x01,
        None => 0x02,
    };
    invoke(s, endpoint, ON_OFF, command, |_| {})?;
    state(s, endpoint)
}

pub fn state<T: Transport>(s: &mut Session<T>, endpoint: u16) -> io::Result<bool> {
    read(s, endpoint, ON_OFF, 0x0000)?.boolean().ok_or_else(|| err("the plug's state is not a boolean"))
}

/// What the plug measures on its outlet.
#[derive(Debug, Clone, Copy, Default)]
pub struct Meter {
    pub volts: Option<f64>,
    pub amps: Option<f64>,
    pub watts: Option<f64>,
}

/// Electrical Measurement (0x0B04): RMS voltage, RMS current and active power, each with its
/// multiplier and divisor, in one request.
pub fn meter<T: Transport>(s: &mut Session<T>, endpoint: u16) -> io::Result<Meter> {
    let v = read_many(s, endpoint, 0x0B04, &[0x0505, 0x0508, 0x050B, 0x0600, 0x0601, 0x0602, 0x0603, 0x0604, 0x0605])?;
    let num = |i: usize| -> Option<f64> {
        match v[i].as_ref()? {
            V::U(n) => Some(*n as f64),
            V::I(n) => Some(*n as f64),
            _ => None,
        }
    };
    // A missing or zero factor counts as 1.
    let factor = |i: usize| num(i).filter(|f| *f != 0.0).unwrap_or(1.0);
    let scaled = |i: usize, m: usize| num(i).map(|x| x * factor(m) / factor(m + 1));
    Ok(Meter { volts: scaled(0, 3), amps: scaled(1, 5), watts: scaled(2, 7) })
}

/// Removes our fabric from the plug, so it can be paired again.
pub fn unpair<T: Transport>(s: &mut Session<T>) -> io::Result<()> {
    let index = read(s, 0, OPERATIONAL_CREDENTIALS, 0x0005)?.uint().ok_or_else(|| err("no fabric index"))?;
    invoke(s, 0, OPERATIONAL_CREDENTIALS, 0x0A, |w| {
        w.u(C(0), index);
    })?;
    Ok(())
}
