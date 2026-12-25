//! `tls` in a browser, which has no connections of this kind: Drongo's
//! library is part of the web pages, its server is not.

use super::imap::Result;
use super::{smtp, Server};
use std::io;
use std::net::TcpStream;

pub type Line = TcpStream;

pub fn to_read(_: &Server) -> Result<Line> {
    Err(io::Error::from(io::ErrorKind::Unsupported).into())
}

pub fn to_send(_: &Server) -> Result<smtp::Client<Line>> {
    Err(io::Error::from(io::ErrorKind::Unsupported).into())
}

pub fn be_patient(_: &smtp::Client<Line>) -> Result<()> {
    Ok(())
}
