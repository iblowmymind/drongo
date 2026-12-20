//! `drongo-executive host:port`: a terminal on a Drongo server's
//! Executive (Telnet, character at a time).

use std::io::{IsTerminal, Read, Write};
use std::net::TcpStream;

const IAC: u8 = 255;
const SB: u8 = 250;
const SE: u8 = 240;

/// Puts the terminal in raw mode while it lives (where `stty` is).
struct Raw(Option<String>);

impl Raw {
    fn new() -> Raw {
        if !cfg!(unix) || !std::io::stdin().is_terminal() {
            return Raw(None);
        }
        let saved = std::process::Command::new("stty").arg("-g").stdin(std::process::Stdio::inherit()).output().ok();
        let saved = saved.filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
        if saved.is_some() {
            let _ = std::process::Command::new("stty").args(drongo::exec::term::RAW_MODE).stdin(std::process::Stdio::inherit()).status();
        }
        Raw(saved)
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        if let Some(s) = &self.0 {
            let _ = std::process::Command::new("stty").arg(s).stdin(std::process::Stdio::inherit()).status();
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(addr), None) = (args.next(), args.next()) else {
        eprintln!("usage: drongo-executive host:port");
        std::process::exit(2);
    };
    let conn = match TcpStream::connect(&addr) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("drongo-executive: {addr}: {e}");
            std::process::exit(1);
        }
    };
    let raw = Raw::new();
    let saved = raw.0.clone();
    let mut reader = conn.try_clone().expect("socket");
    let screen = std::thread::spawn(move || {
        let mut out = std::io::stdout();
        let mut buf = [0u8; 4096];
        // Telnet commands are left out of what is shown.
        let mut state = 0u8;
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            let mut shown = Vec::with_capacity(n);
            for &b in &buf[..n] {
                state = match (state, b) {
                    (0, IAC) => 1,
                    (0, _) => {
                        shown.push(b);
                        0
                    }
                    (1, IAC) => {
                        shown.push(IAC);
                        0
                    }
                    (1, SB) => 3,
                    (1, 251..=254) => 2,
                    (1, _) | (2, _) => 0,
                    (3, IAC) => 4,
                    (4, SE) => 0,
                    (3, _) | (4, _) => 3,
                    _ => 0,
                };
            }
            if out.write_all(&shown).and_then(|_| out.flush()).is_err() {
                break;
            }
        }
        // The server hung up (Quit Connection): put the terminal back and go.
        drop(Raw(saved));
        println!();
        std::process::exit(0);
    });
    let mut w = conn;
    let line_mode = raw.0.is_none();
    let mut input = std::io::stdin();
    let mut buf = [0u8; 256];
    while let Ok(n) = input.read(&mut buf) {
        if n == 0 {
            break;
        }
        let keys: Vec<u8> = buf[..n].iter().map(|&b| if line_mode && b == b'\n' { b'\r' } else { b }).collect();
        if w.write_all(&keys).is_err() {
            break;
        }
    }
    let _ = w.shutdown(std::net::Shutdown::Write);
    let _ = screen.join();
    drop(raw);
    println!();
}
