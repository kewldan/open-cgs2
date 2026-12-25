//! A Matter controller for one smart plug, over the CGS2's own Bluetooth and Wi-Fi.
//!
//! `plug pair CODE` commissions a plug in pairing mode from scratch with its setup code;
//! `plug on|off|toggle|state` switch it; `plug serve` keeps a session for the screen, which
//! writes `on`, `off` or `toggle` to /run/open-cgs2/plug-cmd (or `pair CODE`) and reads
//! /run/open-cgs2/plug.json; `plug unpair` removes our fabric from it.
mod ble;
mod bridge;
mod cert;
mod commission;
mod crypto;
mod fabric;
mod handshake;
mod hci;
mod im;
mod mdns;
mod session;
mod setup;
mod tlv;

use fabric::Fabric;
use serde_json::json;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const STATE: &str = "/run/open-cgs2/plug.json";
const COMMAND: &str = "/run/open-cgs2/plug-cmd";

static SERVING: AtomicBool = AtomicBool::new(false);

/// Progress for whoever watches: the terminal, or the screen through the state file.
pub fn say(msg: &str) {
    eprintln!("{msg}");
    if SERVING.load(Ordering::Relaxed) {
        write_state(&json!({ "paired": false, "pairing": msg }));
    }
}

/// Written when it changes: the loop comes by several times a second.
fn write_state(v: &serde_json::Value) {
    static WRITTEN: Mutex<String> = Mutex::new(String::new());
    let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
    let text = v.to_string();
    if *written == text {
        return;
    }
    let tmp = format!("{STATE}.tmp");
    if std::fs::write(&tmp, &text).and_then(|_| std::fs::rename(tmp, STATE)).is_ok() {
        *written = text;
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("scan") => scan(args.get(1).is_some_and(|a| a == "all")),
        Some("pair") if args.len() > 1 => setup::parse(&args[1..].join("")).and_then(|c| commission::pair(&c)),
        Some(c @ ("on" | "off" | "toggle" | "state")) => once(c),
        Some("pair-ip") if args.len() > 2 => match args[1].parse() {
            Ok(addr) => setup::parse(&args[2..].join("")).and_then(|c| commission::pair_ip(addr, &c)),
            Err(_) => Err(hci::err("pair-ip ADDRESS:PORT CODE")),
        },
        Some("unpair") => unpair(),
        Some("clusters") => clusters(),
        Some("meter") => meter_once(),
        Some("read") if args.len() == 4 => read_raw(&args[1..]),
        Some("serve") => serve(),
        Some("bridge") => bridge::run(),
        _ => {
            eprintln!("usage: plug scan [all] | pair CODE | on | off | toggle | state | meter | unpair | serve | bridge");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("plug: {e}");
            ExitCode::FAILURE
        }
    }
}

fn scan(all: bool) -> std::io::Result<()> {
    let mut hci = hci::Hci::open()?;
    if all {
        let mut seen = std::collections::HashSet::new();
        return hci::scan(&mut hci, Duration::from_secs(10), |addr, _, rssi, data| {
            if seen.insert(*addr) {
                let a: Vec<String> = addr.iter().rev().map(|b| format!("{b:02X}")).collect();
                println!("{} {rssi} dBm {}", a.join(":"), data.iter().map(|b| format!("{b:02x}")).collect::<String>());
            }
            false
        });
    }
    let found = hci::find(&mut hci, Duration::from_secs(10), None)?;
    if found.is_empty() {
        println!("No Matter device in pairing mode nearby");
    }
    for a in found {
        println!("{} {} dBm discriminator {} vendor {:#06x} product {:#06x}", a.addr_string(), a.rssi, a.discriminator, a.vendor, a.product);
    }
    Ok(())
}

fn plug(f: &Fabric) -> std::io::Result<fabric::Plug> {
    f.plug.clone().ok_or_else(|| hci::err("no plug is paired yet: run `plug pair CODE`"))
}

fn once(command: &str) -> std::io::Result<()> {
    let mut f = Fabric::load()?;
    let p = plug(&f)?;
    let (addr, mut s) = commission::connect(&f, p.node, Some(&p.addr), Duration::from_secs(20))?;
    let on = match command {
        "on" => commission::switch(&mut s, p.endpoint, Some(true))?,
        "off" => commission::switch(&mut s, p.endpoint, Some(false))?,
        "toggle" => commission::switch(&mut s, p.endpoint, None)?,
        _ => commission::state(&mut s, p.endpoint)?,
    };
    println!("{} is {}", p.name, if on { "on" } else { "off" });
    if addr.to_string() != p.addr {
        f.plug = Some(fabric::Plug { addr: addr.to_string(), ..p });
        f.save()?;
    }
    Ok(())
}

fn meter_once() -> std::io::Result<()> {
    let f = Fabric::load()?;
    let p = plug(&f)?;
    let (_, mut s) = commission::connect(&f, p.node, Some(&p.addr), Duration::from_secs(20))?;
    let m = commission::meter(&mut s, p.endpoint)?;
    let show = |v: Option<f64>, unit: &str, digits: usize| v.map_or("-".to_string(), |v| format!("{v:.digits$} {unit}"));
    println!("{}: {}, {}, {}", p.name, show(m.volts, "V", 1), show(m.amps, "A", 3), show(m.watts, "W", 1));
    Ok(())
}

/// What the plug offers: each endpoint's server clusters, for working out what it can report.
fn clusters() -> std::io::Result<()> {
    let f = Fabric::load()?;
    let p = plug(&f)?;
    let (_, mut s) = commission::connect(&f, p.node, Some(&p.addr), Duration::from_secs(20))?;
    let parts = im::read(&mut s, 0, 0x001D, 0x0003)?;
    let mut endpoints = vec![0u64];
    endpoints.extend(parts.items().iter().filter_map(|(_, v)| match v { tlv::V::U(n) => Some(*n), _ => None }));
    for ep in endpoints {
        let list = im::read(&mut s, ep as u16, 0x001D, 0x0001)?;
        let ids: Vec<String> = list.items().iter().filter_map(|(_, v)| match v { tlv::V::U(n) => Some(format!("{n:#06x}")), _ => None }).collect();
        println!("endpoint {ep}: {}", ids.join(" "));
    }
    Ok(())
}

/// `plug read ENDPOINT CLUSTER ATTRIBUTE` (numbers, 0x for hex): one attribute as it comes.
fn read_raw(args: &[String]) -> std::io::Result<()> {
    let n = |a: &String| -> std::io::Result<u64> {
        let r = match a.strip_prefix("0x") {
            Some(h) => u64::from_str_radix(h, 16),
            None => a.parse(),
        };
        r.map_err(|_| hci::err(format!("not a number: {a}")))
    };
    let f = Fabric::load()?;
    let p = plug(&f)?;
    let (_, mut s) = commission::connect(&f, p.node, Some(&p.addr), Duration::from_secs(20))?;
    println!("{:?}", im::read(&mut s, n(&args[0])? as u16, n(&args[1])? as u32, n(&args[2])? as u32)?);
    Ok(())
}

fn unpair() -> std::io::Result<()> {
    let f = Fabric::load()?;
    let p = plug(&f)?;
    let (_, mut s) = commission::connect(&f, p.node, Some(&p.addr), Duration::from_secs(20))?;
    commission::unpair(&mut s)?;
    std::fs::remove_file(fabric::path())?;
    println!("Unpaired; the plug can be paired again after a reset");
    Ok(())
}

/// Whether someone may be looking at the plug's readings: the screen is lit, or the control panel's
/// dashboard is open (panel/src/link).
fn seen() -> bool {
    let dark = std::fs::read_to_string("/sys/class/backlight/backlight/brightness").is_ok_and(|b| b.trim() == "0");
    !dark || std::path::Path::new("/run/open-cgs2/watched").exists()
}

/// When the fabric's file last changed.
fn fabric_at() -> Option<std::time::SystemTime> {
    std::fs::metadata(fabric::path()).and_then(|m| m.modified()).ok()
}

/// Serves the screen: commands from /run/open-cgs2/plug-cmd, state in /run/open-cgs2/plug.json.
fn serve() -> std::io::Result<()> {
    SERVING.store(true, Ordering::Relaxed);
    let mut session = None;
    let mut on: Option<bool> = None;
    let mut meter: Option<commission::Meter> = None;
    let mut next_poll = Instant::now();
    let mut next_connect = Instant::now();
    let mut fabric: Option<Fabric> = None;
    let mut loaded = None;
    // What went wrong with pairing stays until the next try.
    let mut failed = false;
    let mut watched = true;
    loop {
        let command = std::fs::read_to_string(COMMAND).ok();
        if command.is_some() {
            let _ = std::fs::remove_file(COMMAND);
        }
        let command = command.map(|c| c.trim().to_string());
        if let Some(code) = command.as_deref().and_then(|c| c.strip_prefix("pair ")) {
            session = None;
            failed = false;
            if let Err(e) = setup::parse(code).and_then(|c| commission::pair(&c)) {
                write_state(&json!({ "paired": false, "error": e.to_string() }));
                failed = true;
                std::thread::sleep(Duration::from_secs(1));
                continue;
            }
            next_connect = Instant::now();
        }
        let at = fabric_at();
        if at.is_none() || at != loaded {
            fabric = at.and_then(|_| Fabric::load().ok());
            loaded = at;
        }
        let Some(f) = fabric.as_mut() else {
            session = None;
            if command.is_none() && !failed {
                write_state(&json!({ "paired": false }));
            }
            std::thread::sleep(Duration::from_millis(300));
            continue;
        };
        let Some(p) = f.plug.clone() else {
            std::thread::sleep(Duration::from_millis(300));
            continue;
        };
        if session.is_none() && Instant::now() >= next_connect {
            match commission::connect(f, p.node, Some(&p.addr), Duration::from_secs(15)) {
                Ok((addr, s)) => {
                    if addr.to_string() != p.addr {
                        f.plug = Some(fabric::Plug { addr: addr.to_string(), ..p.clone() });
                        let _ = f.save();
                    }
                    session = Some(s);
                    next_poll = Instant::now();
                }
                Err(e) => {
                    eprintln!("plug: {e}");
                    next_connect = Instant::now() + Duration::from_secs(20);
                }
            }
        }
        // Someone looks again: with fresh readings.
        let before = std::mem::replace(&mut watched, seen());
        if watched && !before {
            next_poll = Instant::now();
        }
        if let Some(s) = session.as_mut() {
            let result = match command.as_deref() {
                Some("on") => Some(commission::switch(s, p.endpoint, Some(true))),
                Some("off") => Some(commission::switch(s, p.endpoint, Some(false))),
                Some("toggle") => Some(commission::switch(s, p.endpoint, None)),
                _ if Instant::now() >= next_poll => Some(commission::state(s, p.endpoint)),
                _ => None,
            };
            match result {
                Some(Ok(state)) => {
                    on = Some(state);
                    // A plug without a meter just reports nothing.
                    meter = commission::meter(s, p.endpoint).ok();
                    // Power changes while it is on; off, only the voltage does.
                    next_poll = Instant::now() + Duration::from_secs(if !watched { 60 } else if state { 3 } else { 10 });
                }
                Some(Err(e)) => {
                    eprintln!("plug: {e}");
                    session = None;
                    on = None;
                    meter = None;
                    next_connect = Instant::now();
                }
                None => {}
            }
        }
        let m = meter.unwrap_or_default();
        write_state(&json!({
            "paired": true, "name": p.name, "online": session.is_some(), "on": on,
            "volts": m.volts, "amps": m.amps, "watts": m.watts,
        }));
        std::thread::sleep(Duration::from_millis(150));
    }
}
