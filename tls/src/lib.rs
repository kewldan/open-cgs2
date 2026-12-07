//! TCP connections that are plain or TLS (rustls with the Mozilla roots, or a CA file of the
//! user's for a server with its own certificate), for the panel's Home Assistant WebSocket and
//! sensord's MQTT.
use rustls::pki_types::{pem::PemObject, CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

pub enum Stream {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Stream {
    /// The TCP socket underneath, for timeouts and the like.
    pub fn tcp(&self) -> &TcpStream {
        match self {
            Stream::Plain(s) => s,
            Stream::Tls(s) => s.get_ref(),
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Stream::Plain(s) => s.read(buf),
            Stream::Tls(s) => s.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Stream::Plain(s) => s.write(buf),
            Stream::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Stream::Plain(s) => s.flush(),
            Stream::Tls(s) => s.flush(),
        }
    }
}

fn invalid(e: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, e.to_string())
}

/// The roots a server's certificate is checked against: the certificates in `ca` (a PEM file)
/// when given, else the Mozilla roots.
fn config(ca: Option<&str>) -> io::Result<Arc<ClientConfig>> {
    let mut roots = RootCertStore::empty();
    match ca {
        Some(path) => {
            for cert in CertificateDer::pem_file_iter(path).map_err(|e| invalid(format!("{path}: {e}")))? {
                roots.add(cert.map_err(|e| invalid(format!("{path}: {e}")))?).map_err(|e| invalid(format!("{path}: {e}")))?;
            }
        }
        None => roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned()),
    }
    // ring rather than aws-lc-rs: it cross-builds for the device with clang alone. It has no
    // post-quantum key exchange, which is why rustls marks it deprecated.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(invalid)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

/// Connects to `addr` (`host:port`), with TLS when `tls`, checking the certificate for `host`.
/// The handshake happens on the first read or write, within the socket's timeouts.
pub fn connect(addr: &str, tls: bool, ca: Option<&str>, timeout: Duration) -> io::Result<Stream> {
    let sock = addr.to_socket_addrs()?.next().ok_or_else(|| invalid(format!("{addr}: no address")))?;
    let tcp = TcpStream::connect_timeout(&sock, timeout)?;
    tcp.set_read_timeout(Some(timeout))?;
    tcp.set_write_timeout(Some(timeout))?;
    if !tls {
        return Ok(Stream::Plain(tcp));
    }
    let host = addr.rsplit_once(':').map_or(addr, |(h, _)| h).trim_start_matches('[').trim_end_matches(']');
    let name = ServerName::try_from(host.to_string()).map_err(invalid)?;
    let conn = ClientConnection::new(config(ca)?, name).map_err(invalid)?;
    Ok(Stream::Tls(Box::new(StreamOwned::new(conn, tcp))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_with_the_mozilla_roots() {
        assert!(config(None).is_ok());
    }

    #[test]
    fn a_missing_ca_file_is_an_error() {
        assert!(config(Some("/nonexistent/ca.pem")).is_err());
    }

    #[test]
    fn plain_connections_pass_bytes_through() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut b = [0u8; 4];
            s.read_exact(&mut b).unwrap();
            s.write_all(&b).unwrap();
        });
        let mut c = connect(&addr, false, None, Duration::from_secs(2)).unwrap();
        c.write_all(b"ping").unwrap();
        let mut b = [0u8; 4];
        c.read_exact(&mut b).unwrap();
        assert_eq!(&b, b"ping");
        server.join().unwrap();
    }
}
