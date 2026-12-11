//! The interaction model: invoking commands and reading attributes.
use crate::hci::err;
use crate::session::{expect, Session, Transport, INTERACTION_MODEL};
use crate::tlv::{decode, structure, Tag, C, V, W};
use std::io;

const REVISION: u64 = 11;

/// Invokes `command` of `cluster` on `endpoint`, its fields written by `fields`; returns the
/// response's fields, or `V::Null` for a plain success.
pub fn invoke<T: Transport>(s: &mut Session<T>, endpoint: u16, cluster: u32, command: u32, fields: impl FnOnce(&mut W)) -> io::Result<V> {
    let payload = structure(|w| {
        w.boolean(C(0), false).boolean(C(1), false);
        w.array(C(2), |w| {
            w.st(Tag::Anon, |w| {
                w.list(C(0), |w| {
                    w.u(C(0), endpoint as u64).u(C(1), cluster as u64).u(C(2), command as u64);
                });
                w.st(C(1), fields);
            });
        });
        w.u(C(255), REVISION);
    });
    let exchange = s.exchange();
    let (m, _) = s.request(INTERACTION_MODEL, 0x08, exchange, &payload, None)?;
    let what = format!("command {cluster:#06x}/{command:#04x}");
    if m.protocol == INTERACTION_MODEL && m.opcode == 0x01 {
        let v = decode(&m.payload).map_err(err)?;
        return Err(err(format!("{what} refused: status {:#04x}", v.u(0).unwrap_or(0xFF))));
    }
    expect(&m, INTERACTION_MODEL, 0x09, &what)?;
    let v = decode(&m.payload).map_err(err)?;
    let first = v.get(1).and_then(|a| a.items().first()).map(|(_, i)| i).ok_or_else(|| err(format!("{what}: empty response")))?;
    if let Some(data) = first.get(0) {
        return Ok(data.get(1).cloned().unwrap_or(V::Null));
    }
    let status = first.get(1).and_then(|c| c.get(1)).and_then(|st| st.u(0)).unwrap_or(0xFF);
    if status != 0 {
        return Err(err(format!("{what} failed: status {status:#04x}")));
    }
    Ok(V::Null)
}

/// Reads one attribute.
pub fn read<T: Transport>(s: &mut Session<T>, endpoint: u16, cluster: u32, attribute: u32) -> io::Result<V> {
    let payload = structure(|w| {
        w.array(C(0), |w| {
            w.list(Tag::Anon, |w| {
                w.u(C(2), endpoint as u64).u(C(3), cluster as u64).u(C(4), attribute as u64);
            });
        });
        w.boolean(C(3), true);
        w.u(C(255), REVISION);
    });
    let exchange = s.exchange();
    let (m, _) = s.request(INTERACTION_MODEL, 0x02, exchange, &payload, None)?;
    let what = format!("reading {cluster:#06x}/{attribute:#06x}");
    expect(&m, INTERACTION_MODEL, 0x05, &what)?;
    let v = decode(&m.payload).map_err(err)?;
    // ReportData: 3 is MoreChunkedMessages, 4 SuppressResponse; unless suppressed, the device
    // waits for a status response.
    if v.get(4).and_then(V::boolean) != Some(true) {
        s.send(INTERACTION_MODEL, 0x01, exchange, &structure(|w| {
            w.u(C(0), 0).u(C(255), REVISION);
        }))?;
    }
    let report = v.get(1).and_then(|a| a.items().first()).map(|(_, r)| r).ok_or_else(|| err(format!("{what}: empty report")))?;
    if let Some(data) = report.get(1) {
        return data.get(2).cloned().ok_or_else(|| err(format!("{what}: no data")));
    }
    let status = report.get(0).and_then(|st| st.get(1)).and_then(|st| st.u(0)).unwrap_or(0xFF);
    Err(err(format!("{what} failed: status {status:#04x}")))
}

/// Reads several attributes of one cluster in one request: their values in the order asked,
/// None for one the device did not report.
pub fn read_many<T: Transport>(s: &mut Session<T>, endpoint: u16, cluster: u32, attributes: &[u32]) -> io::Result<Vec<Option<V>>> {
    let payload = structure(|w| {
        w.array(C(0), |w| {
            for &a in attributes {
                w.list(Tag::Anon, |w| {
                    w.u(C(2), endpoint as u64).u(C(3), cluster as u64).u(C(4), a as u64);
                });
            }
        });
        w.boolean(C(3), true);
        w.u(C(255), REVISION);
    });
    let exchange = s.exchange();
    let (mut m, _) = s.request(INTERACTION_MODEL, 0x02, exchange, &payload, None)?;
    let what = format!("reading {cluster:#06x}");
    let mut out = vec![None; attributes.len()];
    // The answer may come in chunks, each but the last flagged MoreChunkedMessages and each
    // answered with a status response.
    loop {
        expect(&m, INTERACTION_MODEL, 0x05, &what)?;
        let v = decode(&m.payload).map_err(err)?;
        for (_, report) in v.get(1).map(V::items).unwrap_or(&[]) {
            let Some(data) = report.get(1) else { continue };
            let Some(attr) = data.get(1).and_then(|p| p.u(4)) else { continue };
            if let Some(i) = attributes.iter().position(|&a| a as u64 == attr) {
                out[i] = data.get(2).cloned();
            }
        }
        let more = v.get(3).and_then(V::boolean) == Some(true);
        if v.get(4).and_then(V::boolean) != Some(true) {
            let status = structure(|w| {
                w.u(C(0), 0).u(C(255), REVISION);
            });
            if more {
                m = s.request(INTERACTION_MODEL, 0x01, exchange, &status, None)?.0;
                continue;
            }
            s.send(INTERACTION_MODEL, 0x01, exchange, &status)?;
        }
        if !more {
            return Ok(out);
        }
    }
}
