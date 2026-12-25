//! Connections to a mail provider: always under TLS, and only to a server
//! whose certificate one of the host's own authorities vouches for.

use super::imap::{Failure, Result};
use super::{smtp, Server};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

pub type Line = StreamOwned<ClientConnection, TcpStream>;

/// How long to wait for a server to answer, and for one that was given a
/// message to say that it has it (RFC 5321 4.5.3.2.6).
const PATIENCE: Duration = Duration::from_secs(60);
const TO_TAKE_A_MESSAGE: Duration = Duration::from_secs(600);
/// The port where TLS begins at once; at others mail is handed over after
/// STARTTLS.
const TLS_FROM_THE_START: u16 = 465;

fn connect(at: &Server) -> io::Result<TcpStream> {
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    for a in (at.host.as_str(), at.port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&a, Duration::from_secs(20)) {
            Ok(s) => {
                s.set_read_timeout(Some(PATIENCE))?;
                s.set_write_timeout(Some(PATIENCE))?;
                return Ok(s);
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn secure(at: &Server, line: TcpStream) -> Result<Line> {
    let mut roots = RootCertStore::empty();
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    if roots.is_empty() {
        return Err(io::Error::other("this computer has no certificate authorities").into());
    }
    #[expect(deprecated, reason = "the newer provider needs a C compiler for every platform; ring is still kept up")]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(io::Error::other)?.with_root_certificates(roots).with_no_client_auth();
    let name = ServerName::try_from(at.host.clone()).map_err(io::Error::other)?;
    let mut connection = ClientConnection::new(Arc::new(config), name).map_err(io::Error::other)?;
    let mut line = line;
    // The server's certificate is checked before anything is said.
    while connection.is_handshaking() {
        connection.complete_io(&mut line)?;
    }
    Ok(StreamOwned::new(connection, line))
}

/// A connection to an IMAP server.
pub fn to_read(at: &Server) -> Result<Line> {
    secure(at, connect(at)?)
}

/// An SMTP server that was greeted.
pub fn to_send(at: &Server) -> Result<smtp::Client<Line>> {
    let line = connect(at)?;
    let mut c = if at.port == TLS_FROM_THE_START {
        let mut c = smtp::Client::new(secure(at, line)?);
        c.greet()?;
        c
    } else {
        let mut c = smtp::Client::new(line);
        c.greet()?;
        c.hello()?;
        match c.start_tls() {
            Ok(line) => smtp::Client::new(secure(at, line)?),
            Err(Failure::Refused(why)) => return Err(Failure::Refused(format!("no TLS: {why}"))),
            Err(e) => return Err(e),
        }
    };
    c.hello()?;
    Ok(c)
}

/// Wait longer for a server that is given a message.
pub fn be_patient(c: &smtp::Client<Line>) -> Result<()> {
    Ok(c.line().sock.set_read_timeout(Some(TO_TAKE_A_MESSAGE))?)
}
