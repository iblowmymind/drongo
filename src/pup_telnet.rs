//! Pup Telnet (socket 1): a terminal on the server's Executive, as an
//! IFS gave Chat users its command interpreter.  Bytes are the user's
//! keys and the Executive's output; of the marks, Timing Mark is answered
//! with Timing Mark Reply and Sync (the user's interrupt) types CTRL-C.

use super::bsp::{self, Closed, Conn, Token};
use super::xns::gap::{Caller, Gate, Gateway, Keys, Terminal};
use super::PupNet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub const SOCKET: u32 = 1;
const SYNC: u8 = 1;
const TIMING_MARK: u8 = 5;
const TIMING_MARK_REPLY: u8 = 6;

pub(super) fn listen(net: &Arc<PupNet>, host: u8, gateway: Arc<dyn Gateway>) {
    let log = net.clone();
    bsp::listen(net, host, SOCKET, Arc::new(move |c| serve(c, gateway.as_ref(), &|l| log.log(l))));
}

fn serve(c: &Conn, gateway: &dyn Gateway, log: &dyn Fn(String)) -> Result<(), Closed> {
    let from = format!("Pup {:o}#{:o}#", c.remote.net, c.remote.host);
    let (keys, output) = match gateway.open(Gate::Executive, Caller::Unnamed(&from)) {
        Ok(Terminal { keys: Keys::Bytes(keys), output }) => (keys, output),
        Ok(_) => {
            c.write(b"Executive not available.\r\n")?;
            return c.flush();
        }
        Err(why) => {
            c.write(format!("Executive not available ({why:?}).\r\n").as_bytes())?;
            return c.flush();
        }
    };
    log(format!("telnet: {from} opened an Executive"));
    let done = AtomicBool::new(false);
    std::thread::scope(|s| {
        let done = &done;
        s.spawn(move || {
            // The Executive's output, until it ends (Quit Connection).
            while let Ok(b) = output.recv() {
                if c.write(&b).and_then(|()| c.flush()).is_err() {
                    break;
                }
            }
            done.store(true, Ordering::Relaxed);
        });
        let r = (|| -> Result<(), Closed> {
            while !done.load(Ordering::Relaxed) {
                match c.token_within(Duration::from_millis(200))? {
                    None => {}
                    Some(Token::Bytes(b)) => {
                        for k in b {
                            // Chat sends RETURN LINE FEED; the Executive takes RETURN.
                            if k != b'\n' && keys.send(k).is_err() {
                                return Ok(());
                            }
                        }
                    }
                    Some(Token::Mark(TIMING_MARK)) => c.mark(TIMING_MARK_REPLY)?,
                    Some(Token::Mark(SYNC)) => {
                        let _ = keys.send(crate::exec::term::CTRL_C);
                    }
                    Some(Token::Mark(_)) => {}
                }
            }
            Ok(())
        })();
        // Hang up the Executive; the output thread then ends too.
        drop(keys);
        r
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xns::gap::{Refusal, Terminal};
    use crate::{make_pup, parse_pup, words, Pup, PupAddr};
    use std::sync::mpsc;

    /// An Executive that types back what it gets in capitals, and hangs up on Q.
    struct Shouter;
    impl Gateway for Shouter {
        fn open(&self, gate: Gate, _from: Caller<'_>) -> Result<Terminal, Refusal> {
            assert_eq!(gate, Gate::Executive);
            let (keys, typed) = mpsc::channel::<u8>();
            let (out, output) = mpsc::channel();
            std::thread::spawn(move || {
                out.send(b"> ".to_vec()).ok();
                while let Ok(k) = typed.recv() {
                    if k == b'q' {
                        return;
                    }
                    out.send(vec![k.to_ascii_uppercase()]).ok();
                }
            });
            Ok(Terminal::bytes(keys, output))
        }
    }

    fn frame(socket: u32, ptype: u8, id: u32, data: Vec<u8>) -> Vec<u16> {
        let p = Pup { ptype, id, data, dst: PupAddr { net: 1, host: 1, socket }, src: PupAddr { net: 1, host: 0o105, socket: 0o777 } };
        let mut f = vec![0x0145, 0o1000];
        f.extend(words(&make_pup(&p)));
        f
    }

    struct Chat {
        server: crate::Pup3,
        socket: u32,
        at: u32,
    }

    impl Chat {
        fn open(services: crate::services::Services) -> Chat {
            let mut server = crate::Pup3::new(1, services, 0);
            server.receive(&frame(SOCKET, bsp::RFC, 42, Vec::new()), 0);
            let rfc = Self::next_of(&mut server, |p| p.ptype == bsp::RFC);
            let socket = u32::from_be_bytes(rfc.data[2..].try_into().unwrap());
            server.receive(&frame(socket, bsp::ACK, 42, vec![2, 0, 0, 1, 2, 0]), 0);
            Chat { server, socket, at: 42 }
        }

        /// The next Pup that `want` picks, acknowledging the server's data on the way.
        fn next_of(server: &mut crate::Pup3, want: impl Fn(&Pup) -> bool) -> Pup {
            loop {
                let f = server.replies.recv_timeout(Duration::from_secs(3)).expect("a Pup from the server");
                let bytes: Vec<_> = f[2..].iter().flat_map(|w| w.to_be_bytes()).collect();
                let p = parse_pup(&bytes).unwrap();
                if matches!(p.ptype, bsp::ADATA | bsp::AMARK) {
                    let to = p.id.wrapping_add(p.data.len() as u32);
                    server.receive(&frame(p.src.socket, bsp::ACK, to, vec![2, 0, 0, 1, 2, 0]), 0);
                }
                if want(&p) {
                    return p;
                }
            }
        }

        fn send(&mut self, ptype: u8, data: &[u8]) {
            self.server.receive(&frame(self.socket, ptype, self.at, data.to_vec()), 0);
            self.at += data.len() as u32;
        }

        /// The terminal's output until it holds `until`.
        fn read_until(&mut self, until: &str) -> String {
            let mut seen = String::new();
            while !seen.contains(until) {
                let p = Self::next_of(&mut self.server, |p| matches!(p.ptype, bsp::DATA | bsp::ADATA) && !p.data.is_empty());
                seen.push_str(&String::from_utf8_lossy(&p.data));
            }
            seen
        }
    }

    #[test]
    fn a_chat_user_types_to_the_executive_and_sees_its_answers() {
        let services = crate::services::Services { gateway: Some(Arc::new(Shouter)), ..Default::default() };
        let mut chat = Chat::open(services);
        chat.read_until("> ");
        chat.send(bsp::ADATA, b"ls\r\n");
        // RETURN goes through; Chat's LINE FEED after it does not.
        assert_eq!(chat.read_until("LS\r"), "LS\r");
        chat.send(bsp::ADATA, b"q");
        chat.send(bsp::END, b"");
    }

    #[test]
    fn a_timing_mark_is_answered_with_a_timing_mark_reply() {
        let services = crate::services::Services { gateway: Some(Arc::new(Shouter)), ..Default::default() };
        let mut chat = Chat::open(services);
        chat.send(bsp::AMARK, &[TIMING_MARK]);
        let reply = Chat::next_of(&mut chat.server, |p| matches!(p.ptype, bsp::MARK | bsp::AMARK));
        assert_eq!(reply.data, [TIMING_MARK_REPLY]);
    }

    #[test]
    fn a_server_without_an_executive_has_no_telnet_listener() {
        let services = crate::services::Services { pup_time: true, ..Default::default() };
        let mut server = crate::Pup3::new(1, services, 0);
        server.receive(&frame(SOCKET, bsp::RFC, 42, Vec::new()), 0);
        assert!(server.replies.recv_timeout(Duration::from_millis(300)).is_err());
    }

    #[test]
    fn an_echo_server_answers_echo_me_with_i_am_echo() {
        let services = crate::services::Services { pup_time: true, ..Default::default() };
        let mut server = crate::Pup3::new(1, services, 0);
        server.receive(&frame(5, 1, 7, b"ping".to_vec()), 0);
        let f = server.replies.recv_timeout(Duration::from_secs(2)).unwrap();
        let bytes: Vec<_> = f[2..].iter().flat_map(|w| w.to_be_bytes()).collect();
        let p = parse_pup(&bytes).unwrap();
        assert_eq!((p.ptype, p.id, p.data.as_slice(), p.dst.socket), (2, 7, &b"ping"[..], 0o777));
    }
}
