//! Finds a commissioned Matter node on the network: a one-shot multicast DNS query for its
//! operational service `<fabric>-<node>._matter._tcp.local`, over IPv6 and IPv4, answered
//! straight back to our port.
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6, UdpSocket};
use std::time::{Duration, Instant};

fn qname(name: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for label in name.trim_end_matches('.').split('.') {
        out.push(label.len() as u8);
        out.extend_from_slice(label.as_bytes());
    }
    out.push(0);
    out
}

fn query(name: &str, types: &[u16]) -> Vec<u8> {
    let mut q = vec![0, 0, 0, 0, 0, types.len() as u8, 0, 0, 0, 0, 0, 0];
    for t in types {
        q.extend_from_slice(&qname(name));
        q.extend_from_slice(&t.to_be_bytes());
        q.extend_from_slice(&[0x00, 0x01]);
    }
    q
}

/// A name at `pos`, following compression pointers; returns it and the position after it.
fn read_name(m: &[u8], mut pos: usize) -> Option<(String, usize)> {
    let mut labels = Vec::new();
    let mut end = None;
    for _ in 0..64 {
        let len = *m.get(pos)? as usize;
        if len == 0 {
            return Some((labels.join("."), end.unwrap_or(pos + 1)));
        }
        if len & 0xC0 == 0xC0 {
            end.get_or_insert(pos + 2);
            pos = ((len & 0x3F) << 8) | *m.get(pos + 1)? as usize;
            continue;
        }
        labels.push(String::from_utf8_lossy(m.get(pos + 1..pos + 1 + len)?).into_owned());
        pos += 1 + len;
    }
    None
}

#[derive(Default, Debug)]
struct Found {
    target: Option<(String, u16)>,
    addrs: Vec<(String, IpAddr)>,
}

fn parse(m: &[u8], instance: &str, found: &mut Found) -> Option<()> {
    let count = |i: usize| u16::from_be_bytes([m[i], m[i + 1]]) as usize;
    if m.len() < 12 {
        return None;
    }
    let (qd, rr) = (count(4), count(6) + count(8) + count(10));
    let mut pos = 12;
    for _ in 0..qd {
        pos = read_name(m, pos)?.1 + 4;
    }
    for _ in 0..rr {
        let (name, p) = read_name(m, pos)?;
        let ty = u16::from_be_bytes([*m.get(p)?, *m.get(p + 1)?]);
        let len = u16::from_be_bytes([*m.get(p + 8)?, *m.get(p + 9)?]) as usize;
        let data = p + 10;
        let rdata = m.get(data..data + len)?;
        let lower = name.to_ascii_lowercase();
        match ty {
            33 if lower.starts_with(&instance.to_ascii_lowercase()) && rdata.len() > 6 => {
                let port = u16::from_be_bytes([rdata[4], rdata[5]]);
                found.target = Some((read_name(m, data + 6)?.0.to_ascii_lowercase(), port));
            }
            28 if rdata.len() == 16 => {
                found.addrs.push((lower, IpAddr::V6(Ipv6Addr::from(<[u8; 16]>::try_from(rdata).ok()?))));
            }
            1 if rdata.len() == 4 => {
                found.addrs.push((lower, IpAddr::V4(Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3]))));
            }
            _ => {}
        }
        pos = data + len;
    }
    Some(())
}

fn ifindex(name: &str) -> u32 {
    let c = std::ffi::CString::new(name).unwrap();
    unsafe { libc::if_nametoindex(c.as_ptr()) }
}

/// The node's addresses, best first: global or unique-local IPv6, then link-local, then IPv4.
pub fn resolve(instance: &str, time: Duration) -> io::Result<Vec<SocketAddr>> {
    let full = format!("{instance}._matter._tcp.local");
    let scope = ifindex("wlan0");
    let v6 = UdpSocket::bind("[::]:0")?;
    let v4 = UdpSocket::bind("0.0.0.0:0")?;
    v6.set_read_timeout(Some(Duration::from_millis(100)))?;
    v4.set_read_timeout(Some(Duration::from_millis(100)))?;
    let mut found = Found::default();
    let until = Instant::now() + time;
    let mut next_query = Instant::now();
    let mut buf = [0u8; 1500];
    while Instant::now() < until {
        if Instant::now() >= next_query {
            let srv = query(&full, &[33]);
            let _ = v6.send_to(&srv, SocketAddrV6::new("ff02::fb".parse().unwrap(), 5353, 0, scope));
            let _ = v4.send_to(&srv, "224.0.0.251:5353");
            if let Some((host, _)) = &found.target {
                let a = query(host, &[28, 1]);
                let _ = v6.send_to(&a, SocketAddrV6::new("ff02::fb".parse().unwrap(), 5353, 0, scope));
                let _ = v4.send_to(&a, "224.0.0.251:5353");
            }
            next_query = Instant::now() + Duration::from_millis(1000);
        }
        for s in [&v6, &v4] {
            if let Ok(n) = s.recv(&mut buf) {
                parse(&buf[..n], instance, &mut found);
            }
        }
        if let Some((host, port)) = &found.target {
            let mut addrs: Vec<IpAddr> = found.addrs.iter().filter(|(n, _)| n == host).map(|(_, a)| *a).collect();
            if !addrs.is_empty() {
                addrs.sort_by_key(|a| match a {
                    IpAddr::V6(v) if v.segments()[0] & 0xffc0 == 0xfe80 => 1,
                    IpAddr::V6(_) => 0,
                    IpAddr::V4(_) => 2,
                });
                return Ok(addrs
                    .into_iter()
                    .map(|a| match a {
                        IpAddr::V6(v) if v.segments()[0] & 0xffc0 == 0xfe80 => SocketAddr::V6(SocketAddrV6::new(v, *port, 0, scope)),
                        a => SocketAddr::new(a, *port),
                    })
                    .collect());
            }
        }
    }
    Err(crate::hci::err(format!("{instance} not found on the network")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_srv_and_aaaa() {
        // An answer with an SRV for the instance and an AAAA for its host, the host name compressed.
        let mut m = vec![0, 0, 0x84, 0, 0, 0, 0, 2, 0, 0, 0, 0];
        let inst = qname("AB-CD._matter._tcp.local");
        m.extend_from_slice(&inst);
        m.extend_from_slice(&[0, 33, 0x80, 1, 0, 0, 0, 120]);
        let host = qname("plug.local");
        let rd: Vec<u8> = [&[0u8, 0, 0, 0, 0x15, 0xA4][..], &host].concat();
        m.extend_from_slice(&(rd.len() as u16).to_be_bytes());
        let host_at = m.len() + 6;
        m.extend_from_slice(&rd);
        m.extend_from_slice(&[0xC0, host_at as u8, 0, 28, 0x80, 1, 0, 0, 0, 120, 0, 16]);
        m.extend_from_slice(&[0xfd, 0xa9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
        let mut f = Found::default();
        parse(&m, "AB-CD", &mut f).unwrap();
        assert_eq!(f.target, Some(("plug.local".into(), 5540)));
        assert_eq!(f.addrs[0].0, "plug.local");
    }
}
