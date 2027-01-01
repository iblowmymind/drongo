//! SSH transport for asynchronous terminal emulation ports.
//!
//! The host's key is remembered the first time and must be the same from
//! then on (`known`).  The user is let in by the port's private key, by a
//! password or by what the host asks (keyboard-interactive), in whatever
//! order and number the host wants; a missing user name, a key's passphrase
//! and the host's questions are asked on the terminal, secrets without
//! echo.  Nothing waits for a silent host for ever, and a user who hangs up
//! ends the session wherever it is.

#[cfg(target_family = "wasm")]
use super::{known::Known, Port, Statistics};
#[cfg(target_family = "wasm")]
use std::sync::{mpsc, Arc};

/// A port's private key for its SSH host.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum PrivateKey {
    #[default]
    None,
    /// In OpenSSH's or another PEM form.
    Pem(String),
    /// As it is on disk, where this server's secret does not open it (the
    /// prefix's secret is another one now): kept, but of no use.
    Unreadable(Vec<u8>),
}

impl PrivateKey {
    /// How the API names it.
    pub fn state(&self) -> &'static str {
        match self {
            PrivateKey::None => "none",
            PrivateKey::Pem(_) => "kept",
            PrivateKey::Unreadable(_) => "unreadable",
        }
    }
}

#[cfg(target_family = "wasm")]
pub(crate) fn validate_key(_pem: &str) -> Result<(), String> {
    Err("SSH is not available in this build.".into())
}

#[cfg(target_family = "wasm")]
pub fn bridge(_port: &Port, _known: Known, _keys: mpsc::Receiver<u8>, out: mpsc::SyncSender<Vec<u8>>, _stats: Arc<Statistics>, _tap: crate::cms::Tap) {
    let _ = out.send(b"\r\nSSH is not available in this build.\r\n".to_vec());
}

#[cfg(not(target_family = "wasm"))]
mod imp {
    use super::super::known::{address, HostKey, Known};
    use super::super::{Port, Statistics, MAX_ADDRESSES, MAX_SSH_KEY};
    use super::PrivateKey as PortKey;
    use crate::cms::Tap;
    use russh::client::{self, AuthResult, Config, Handle, KeyboardInteractiveAuthResponse};
    use russh::keys::ssh_key::{Algorithm, HashAlg};
    use russh::keys::{decode_secret_key, PrivateKey, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
    use russh::{ChannelMsg, MethodKind, MethodSet};
    use std::future::Future;
    use std::sync::atomic::Ordering;
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::Duration;
    use tokio::net::TcpStream;
    use tokio::sync::{mpsc as tmpsc, watch};
    use tokio::time::{sleep, timeout, Instant};

    /// The times a password, or a key's passphrase, may be wrong.
    const MAX_AUTH_ATTEMPTS: usize = 3;
    /// The steps of a host that wants several (a key, then a code).
    const MAX_STEPS: usize = 8;
    /// The questions a host may ask at once, the times it may ask, and the
    /// characters shown of each text.
    const MAX_PROMPTS: usize = 16;
    const MAX_ROUNDS: usize = 16;
    const MAX_TEXT: usize = 2000;
    /// The longest answer typed.
    const MAX_LINE: usize = 1024;
    /// The keys that wait for the host; more are lost, as on a line.
    const MAX_TYPED: usize = 8192;
    /// The most sent to the host at once.
    const MAX_SENT: usize = 1024;

    const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
    /// How long each answer of the host is waited for, until the session is
    /// open.
    const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);
    /// How long the last output is waited for once the host's program has
    /// ended, and the last keys once the user has hung up.
    const LINGER: Duration = Duration::from_secs(5);
    /// An open session is looked at this often, and is lost after three
    /// looks without an answer.
    const KEEPALIVE: Duration = Duration::from_secs(60);
    const KEEPALIVES: usize = 3;
    /// How long the host is given to hear goodbye.
    const GOODBYE: Duration = Duration::from_secs(1);

    type Link = Handle<ClientHandler>;

    /// What a host's key turned out to be.
    #[derive(Clone)]
    enum Shown {
        Same,
        New(HostKey),
        Changed(HostKey),
    }

    struct ClientHandler {
        known: Option<HostKey>,
        shown: Arc<Mutex<Option<Shown>>>,
    }

    impl client::Handler for ClientHandler {
        type Error = russh::Error;

        async fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
            // Certificates are not asked for.
            let PublicKeyOrCertificate::PublicKey { key, .. } = key else { return Ok(false) };
            let text = key.to_openssh()?;
            let shown = HostKey { key: text.split(' ').take(2).collect::<Vec<_>>().join(" "), fingerprint: key.fingerprint(HashAlg::Sha256).to_string() };
            let shown = match &self.known {
                None => Shown::New(shown),
                Some(k) if k.key == shown.key => Shown::Same,
                Some(_) => Shown::Changed(shown),
            };
            let same = !matches!(shown, Shown::Changed(_));
            *self.shown.lock().unwrap_or_else(|p| p.into_inner()) = Some(shown);
            Ok(same)
        }
    }

    pub(crate) fn validate_key(pem: &str) -> Result<(), String> {
        if pem.trim().is_empty() {
            return Err("The private key file is empty.".into());
        }
        if pem.len() > MAX_SSH_KEY {
            return Err("The private key file is too large.".into());
        }
        match decode_secret_key(pem, None) {
            Ok(_) | Err(russh::keys::Error::KeyIsEncrypted) => Ok(()),
            Err(e) => Err(format!("Invalid SSH private key: {e}")),
        }
    }

    /// The settings of a connection: a host known by one kind of key is
    /// asked for that kind first, for it may have several.
    fn config(known: Option<&HostKey>) -> Config {
        let mut c = Config::default();
        (c.keepalive_interval, c.keepalive_max) = (Some(KEEPALIVE), KEEPALIVES);
        if let Some(kind) = known.and_then(|k| k.key.split(' ').next()) {
            let same = |a: &Algorithm| match a {
                Algorithm::Rsa { .. } => kind == "ssh-rsa",
                a => a.as_str() == kind,
            };
            let mut keys = c.preferred.key.to_vec();
            keys.sort_by_key(|a| !same(a));
            c.preferred.key = keys.into();
        }
        c
    }

    /// Why a session went no further; what there is to say of it has been
    /// said.
    struct Ended;

    /// The user's terminal.
    struct Terminal {
        keys: tmpsc::Receiver<u8>,
        out: mpsc::SyncSender<Vec<u8>>,
        after_cr: bool,
    }

    impl Terminal {
        fn put(&self, bytes: &[u8]) -> Result<(), Ended> {
            self.out.send(bytes.to_vec()).map_err(|_| Ended)
        }

        /// A line of Drongo's own.
        fn say(&self, text: &str) -> Result<(), Ended> {
            self.put(format!("{text}\r\n").as_bytes())
        }

        /// What the host wants shown before its questions.
        fn show(&self, text: &str) -> Result<(), Ended> {
            let text: String = text.chars().take(MAX_TEXT).collect();
            let text = text.trim_end();
            if text.is_empty() {
                return Ok(());
            }
            self.say(&text.replace("\r\n", "\n").replace('\n', "\r\n"))
        }

        /// Read a line while `link` stands; CTRL-C, or CTRL-D on an empty
        /// line, ends the session.
        async fn line(&mut self, link: &Link, prompt: &str, echo: bool) -> Result<String, Ended> {
            self.put(prompt.as_bytes())?;
            let mut buf: Vec<u8> = Vec::new();
            loop {
                let b = tokio::select! {
                    b = self.keys.recv() => b.ok_or(Ended)?,
                    () = sleep(Duration::from_secs(1)) => {
                        if link.is_closed() {
                            self.say("\r\nThe host closed the connection.")?;
                            return Err(Ended);
                        }
                        continue;
                    }
                };
                if std::mem::take(&mut self.after_cr) && b == b'\n' {
                    continue;
                }
                match b {
                    b'\r' | b'\n' => {
                        self.after_cr = b == b'\r';
                        self.put(b"\r\n")?;
                        return Ok(String::from_utf8_lossy(&buf).into_owned());
                    }
                    0x08 | 0x7f => {
                        if buf.pop().is_some() && echo {
                            self.put(b"\x08 \x08")?;
                        }
                    }
                    0x03 => {
                        self.put(b"^C\r\n")?;
                        return Err(Ended);
                    }
                    0x04 if buf.is_empty() => {
                        self.put(b"\r\n")?;
                        return Err(Ended);
                    }
                    0x20..=0x7e if buf.len() < MAX_LINE => {
                        buf.push(b);
                        if echo {
                            self.put(&[b])?;
                        }
                    }
                    _ => {}
                }
            }
        }

        /// What the host answers, unless it is silent for too long.
        async fn answer<T>(&self, what: &str, asked: impl Future<Output = Result<T, russh::Error>>) -> Result<T, Ended> {
            let why = match timeout(ANSWER_TIMEOUT, asked).await {
                Ok(Ok(t)) => return Ok(t),
                Ok(Err(e)) => e.to_string(),
                Err(_) => "the host does not answer".to_string(),
            };
            self.say(&format!("\r\nSSH {what} failed: {why}"))?;
            Err(Ended)
        }
    }

    async fn call(host: &str) -> Option<TcpStream> {
        let addresses: Vec<_> = timeout(CONNECT_TIMEOUT, tokio::net::lookup_host(address(host))).await.ok()?.ok()?.take(MAX_ADDRESSES).collect();
        for a in addresses {
            if let Ok(Ok(stream)) = timeout(CONNECT_TIMEOUT, TcpStream::connect(a)).await {
                let _ = stream.set_nodelay(true);
                return Some(stream);
            }
        }
        None
    }

    /// Call the host and agree on keys with it, if it is the one it was.
    async fn connect(port: &Port, known: Known, t: &Terminal) -> Result<Link, Ended> {
        let Some(stream) = call(&port.host).await else {
            t.say("\r\nmedium connection failed (bad phone number or no answer)")?;
            return Err(Ended);
        };
        let shown = Arc::new(Mutex::new(None));
        let handler = ClientHandler { known: known.key.clone(), shown: shown.clone() };
        let connecting = client::connect_stream(Arc::new(config(known.key.as_ref())), stream, handler);
        let link = timeout(ANSWER_TIMEOUT, connecting).await;
        let shown = shown.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let (Some(Shown::Changed(now)), Some(was)) = (&shown, &known.key) {
            t.say("\r\nThe host's key is not the one it had, so it may be another host.  Not connected.")?;
            t.say(&format!("Its key was {}", was.fingerprint))?;
            t.say(&format!("It is now   {}", now.fingerprint))?;
            t.say("If the host was given a new key, have an administrator make the port forget the old one.")?;
            return Err(Ended);
        }
        let link = t.answer("connection", async { link.unwrap_or(Err(russh::Error::ConnectionTimeout)) }).await?;
        if let Some(Shown::New(k)) = shown {
            t.say(&format!("\r\nFirst connection to this host.  Its key is {}", k.fingerprint))?;
            if let Some(learn) = known.learn {
                learn(&k);
            }
        }
        Ok(link)
    }

    /// Where a user stands with the host.
    enum Step {
        In,
        /// Not in yet: what the host would take next, and whether what was
        /// just given was right (it wants more than one).
        Next(MethodSet, bool),
    }

    impl From<AuthResult> for Step {
        fn from(r: AuthResult) -> Step {
            match r {
                AuthResult::Success => Step::In,
                AuthResult::Failure { remaining_methods, partial_success } => Step::Next(remaining_methods, partial_success),
            }
        }
    }

    /// The port's private key, its passphrase asked for; None where there
    /// is none to use.
    async fn private_key(link: &Link, port: &Port, t: &mut Terminal) -> Result<Option<PrivateKey>, Ended> {
        let pem = match &port.ssh_key {
            PortKey::None => return Ok(None),
            PortKey::Pem(pem) => pem,
            PortKey::Unreadable(_) => {
                t.say("\r\nThe port's private key can no longer be read.  An administrator must give it again.")?;
                return Ok(None);
            }
        };
        match decode_secret_key(pem, None) {
            Ok(k) => return Ok(Some(k)),
            Err(russh::keys::Error::KeyIsEncrypted) => {}
            Err(e) => {
                t.say(&format!("\r\nCould not read private key: {e}"))?;
                return Ok(None);
            }
        }
        for _ in 0..MAX_AUTH_ATTEMPTS {
            let pass = t.line(link, "Passphrase: ", false).await?;
            match decode_secret_key(pem, Some(&pass)) {
                Ok(k) => return Ok(Some(k)),
                Err(_) => t.say("Bad passphrase, try again.")?,
            }
        }
        Ok(None)
    }

    /// Answer the host's own questions; whether it asked any, and where
    /// that left the user.
    async fn questions(link: &mut Link, user: &str, t: &mut Terminal) -> Result<(bool, Step), Ended> {
        let mut asked = false;
        let mut r = t.answer("authentication", link.authenticate_keyboard_interactive_start(user, None)).await?;
        for _ in 0..MAX_ROUNDS {
            let (name, instructions, prompts) = match r {
                KeyboardInteractiveAuthResponse::Success => return Ok((asked, Step::In)),
                KeyboardInteractiveAuthResponse::Failure { remaining_methods, partial_success } => return Ok((asked, Step::Next(remaining_methods, partial_success))),
                KeyboardInteractiveAuthResponse::InfoRequest { name, instructions, prompts } => (name, instructions, prompts),
            };
            if prompts.len() > MAX_PROMPTS {
                break;
            }
            t.show(&name)?;
            t.show(&instructions)?;
            let mut answers = Vec::new();
            for p in &prompts {
                asked = true;
                let prompt: String = p.prompt.chars().take(MAX_TEXT).collect();
                answers.push(t.line(link, &prompt, p.echo).await?);
            }
            r = t.answer("authentication", link.authenticate_keyboard_interactive_respond(answers)).await?;
        }
        t.say("\r\nThe host asks too many questions.")?;
        Err(Ended)
    }

    async fn authenticate(link: &mut Link, port: &Port, t: &mut Terminal) -> Result<(), Ended> {
        let mut user = port.ssh_user.trim().to_string();
        while user.is_empty() {
            user = t.line(link, "login: ", true).await?.trim().to_string();
        }
        // What the host takes is told by its answer to no method at all.
        let mut step: Step = t.answer("authentication", link.authenticate_none(&user)).await?.into();
        let mut key_left = true;
        let mut failures = 0;
        let mut methods = MethodSet::empty();
        for n in 0..MAX_STEPS {
            match &step {
                Step::In => return Ok(()),
                // Some hosts leave out what has just failed: it may be tried
                // again all the same.
                Step::Next(next, right) if *right || n == 0 => methods = next.clone(),
                Step::Next(..) => {}
            }
            let takes = |m| methods.contains(&m);
            let (asks, password) = (takes(MethodKind::KeyboardInteractive), takes(MethodKind::Password));
            if takes(MethodKind::PublicKey) && std::mem::take(&mut key_left) {
                if let Some(key) = private_key(link, port, t).await? {
                    let hash = t.answer("authentication", link.best_supported_rsa_hash()).await?.flatten();
                    let key = PrivateKeyWithHashAlg::new(Arc::new(key), hash);
                    step = t.answer("authentication", link.authenticate_publickey(&user, key)).await?.into();
                    if matches!(step, Step::Next(_, false)) {
                        t.say("\r\nPublic key authentication failed.")?;
                    }
                    continue;
                }
            }
            let mut answered = false;
            if asks {
                (answered, step) = questions(link, &user, t).await?;
            }
            // A host may offer questions and have none.
            if !answered && matches!(step, Step::Next(_, false)) && password {
                let typed = t.line(link, "Password: ", false).await?;
                step = t.answer("authentication", link.authenticate_password(&user, typed)).await?.into();
                answered = true;
            }
            if let Step::Next(_, false) = step {
                failures += 1;
                if !answered || failures == MAX_AUTH_ATTEMPTS {
                    break;
                }
                t.say("Permission denied, please try again.")?;
            }
        }
        if matches!(step, Step::In) {
            return Ok(());
        }
        t.say("Permission denied.")?;
        Err(Ended)
    }

    /// Carry the keys to the host and what it sends back, until either ends.
    async fn carry(channel: russh::Channel<client::Msg>, t: Terminal, hung_up: impl Future<Output = ()>, stats: &Statistics, tap: &Tap) {
        let (mut from_host, to_host) = channel.split();
        let Terminal { mut keys, out, .. } = t;
        let typing = async {
            while let Some(k) = keys.recv().await {
                let mut buf = vec![k];
                while buf.len() < MAX_SENT {
                    let Ok(k) = keys.try_recv() else { break };
                    buf.push(k);
                }
                stats.sent.fetch_add(buf.len() as u64, Ordering::Relaxed);
                tap.put(&buf);
                if to_host.data_bytes(buf).await.is_err() {
                    // The host is gone: what it sent last still comes.
                    std::future::pending::<()>().await;
                }
            }
            let _ = to_host.eof().await;
        };
        let showing = async {
            // Once its program has ended only the last output is waited for.
            let mut until: Option<Instant> = None;
            loop {
                let msg = match until {
                    None => from_host.wait().await,
                    Some(t) => tokio::time::timeout_at(t, from_host.wait()).await.unwrap_or(None),
                };
                match msg {
                    Some(ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. }) => {
                        stats.received.fetch_add(data.len() as u64, Ordering::Relaxed);
                        tap.get(&data);
                        if !data.is_empty() && out.send(data.to_vec()).is_err() {
                            return;
                        }
                    }
                    Some(ChannelMsg::Eof | ChannelMsg::ExitStatus { .. } | ChannelMsg::ExitSignal { .. }) => {
                        until.get_or_insert_with(|| Instant::now() + LINGER);
                    }
                    Some(ChannelMsg::Close) | None => return,
                    Some(_) => {}
                }
            }
        };
        let lost = async {
            hung_up.await;
            sleep(LINGER).await;
        };
        tokio::select! {
            () = typing => {}
            () = showing => {}
            () = lost => {}
        }
    }

    /// Everything up to the host's shell.
    async fn open(link: &mut Link, port: &Port, t: &mut Terminal) -> Result<russh::Channel<client::Msg>, Ended> {
        authenticate(link, port, t).await?;
        let channel = t.answer("session", link.channel_open_session()).await?;
        let term = if port.terminal_type.is_empty() { "vt100" } else { port.terminal_type.as_str() };
        t.answer("terminal request", channel.request_pty(false, term, 80, 24, 0, 0, &[])).await?;
        t.answer("shell request", channel.request_shell(false)).await?;
        Ok(channel)
    }

    async fn run(port: Port, known: Known, mut t: Terminal, mut line: watch::Receiver<()>, stats: Arc<Statistics>, tap: Tap) {
        // The sender goes with the user.
        let mut hung_up = std::pin::pin!(async move { while line.changed().await.is_ok() {} });
        let link = tokio::select! {
            r = connect(&port, known, &t) => r,
            () = &mut hung_up => return,
        };
        let Ok(mut link) = link else { return };
        let channel = tokio::select! {
            r = open(&mut link, &port, &mut t) => r,
            () = &mut hung_up => Err(Ended),
        };
        if let Ok(channel) = channel {
            stats.connections.fetch_add(1, Ordering::Relaxed);
            stats.in_use.store(1, Ordering::Relaxed);
            carry(channel, t, hung_up, &stats, &tap).await;
            stats.in_use.store(0, Ordering::Relaxed);
        }
        let _ = timeout(GOODBYE, link.disconnect(russh::Disconnect::ByApplication, "", "en")).await;
    }

    pub fn bridge(port: &Port, known: Known, keys: mpsc::Receiver<u8>, out: mpsc::SyncSender<Vec<u8>>, stats: Arc<Statistics>, tap: Tap) {
        let (typed, rx) = tmpsc::channel(MAX_TYPED);
        let (line, hung_up) = watch::channel(());
        // It always takes the keys, so that a user who hangs up is noticed
        // though the host takes none.
        std::thread::spawn(move || {
            let _line = line;
            while let Ok(b) = keys.recv() {
                if let Err(tmpsc::error::TrySendError::Closed(_)) = typed.try_send(b) {
                    break;
                }
            }
        });
        let t = Terminal { keys: rx, out, after_cr: false };
        match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(rt) => {
                rt.block_on(run(port.clone(), known, t, hung_up, stats, tap));
                // A name still being looked up is not waited for.
                rt.shutdown_background();
            }
            Err(e) => {
                let _ = t.say(&format!("\r\nSSH runtime error: {e}"));
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::super::super::Protocol;
        use super::*;
        use russh::keys::ssh_key::{self, Algorithm, LineEnding};
        use russh::keys::PublicKey;
        use russh::server::{self, Auth, ChannelOpenHandle, Msg as ServerMsg, Server as _, Session, VerifiedPublicKey};
        use russh::ChannelId;
        use std::sync::Mutex;

        /// Adapter over `ssh_key::getrandom::SysRng` / `rand_core` 0.10.
        struct TestRng;

        impl ssh_key::rand_core::TryRng for TestRng {
            type Error = std::convert::Infallible;

            fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
                let mut b = [0u8; 4];
                self.try_fill_bytes(&mut b)?;
                Ok(u32::from_le_bytes(b))
            }

            fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
                let mut b = [0u8; 8];
                self.try_fill_bytes(&mut b)?;
                Ok(u64::from_le_bytes(b))
            }

            fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Self::Error> {
                let _ = getrandom::fill(dest);
                Ok(())
            }
        }

        impl ssh_key::rand_core::TryCryptoRng for TestRng {}

        #[derive(Clone, Default)]
        struct TestServer {
            expected_user: String,
            expected_password: String,
            expected_key: Option<PublicKey>,
            /// What it asks in its own words: each question, whether the
            /// answer is echoed, and the right one.
            questions: Vec<(&'static str, bool, &'static str)>,
            /// The key alone does not do: the questions follow.
            wants_both: bool,
            /// The key it is known by; a new one if none.
            host_key: Option<PrivateKey>,
            seen_term: Arc<Mutex<Option<String>>>,
        }

        impl server::Server for TestServer {
            type Handler = TestHandler;
            fn new_client(&mut self, _: Option<std::net::SocketAddr>) -> TestHandler {
                TestHandler {
                    cfg: self.clone(),
                    channel: None,
                }
            }
        }

        struct TestHandler {
            cfg: TestServer,
            channel: Option<ChannelId>,
        }

        impl server::Handler for TestHandler {
            type Error = russh::Error;

            async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
                if user == self.cfg.expected_user && password == self.cfg.expected_password {
                    Ok(Auth::Accept)
                } else {
                    Ok(Auth::Reject { proceed_with_methods: None, partial_success: false })
                }
            }

            async fn auth_publickey(&mut self, user: &str, key: VerifiedPublicKey<'_>) -> Result<Auth, Self::Error> {
                if user == self.cfg.expected_user && self.cfg.expected_key.as_ref().is_some_and(|k| k == key.public_key) {
                    if self.cfg.wants_both {
                        return Ok(Auth::Reject { proceed_with_methods: Some(MethodSet::from(&[MethodKind::KeyboardInteractive][..])), partial_success: true });
                    }
                    Ok(Auth::Accept)
                } else {
                    Ok(Auth::Reject { proceed_with_methods: None, partial_success: false })
                }
            }

            async fn auth_keyboard_interactive<'a>(&'a mut self, _user: &str, _submethods: &str, response: Option<server::Response<'a>>) -> Result<Auth, Self::Error> {
                let asked = &self.cfg.questions;
                let Some(answers) = response.filter(|_| !asked.is_empty()) else {
                    if asked.is_empty() {
                        return Ok(Auth::Reject { proceed_with_methods: None, partial_success: false });
                    }
                    return Ok(Auth::Partial { name: "".into(), instructions: "Welcome.\nAnswer these.".into(), prompts: asked.iter().map(|q| (q.0.into(), q.1)).collect::<Vec<_>>().into() });
                };
                let right = answers.map(|a| String::from_utf8_lossy(&a).into_owned()).eq(asked.iter().map(|q| q.2.to_string()));
                Ok(if right { Auth::Accept } else { Auth::Reject { proceed_with_methods: None, partial_success: false } })
            }

            async fn channel_open_session(&mut self, channel: russh::Channel<ServerMsg>, reply: ChannelOpenHandle, _session: &mut Session) -> Result<(), Self::Error> {
                self.channel = Some(channel.id());
                reply.accept().await;
                Ok(())
            }

            async fn pty_request(&mut self, channel: ChannelId, term: &str, _col: u32, _row: u32, _px_w: u32, _px_h: u32, _modes: &[(russh::Pty, u32)], session: &mut Session) -> Result<(), Self::Error> {
                *self.cfg.seen_term.lock().unwrap() = Some(term.to_string());
                session.channel_success(channel)?;
                Ok(())
            }

            async fn shell_request(&mut self, channel: ChannelId, session: &mut Session) -> Result<(), Self::Error> {
                session.channel_success(channel)?;
                session.data(channel, b"SHELL> ".as_slice())?;
                Ok(())
            }

            async fn data(&mut self, channel: ChannelId, data: &[u8], session: &mut Session) -> Result<(), Self::Error> {
                if data == b"q" {
                    // The program's end is told before the last of what it wrote.
                    session.exit_status_request(channel, 0)?;
                    session.data(channel, b"last words".as_slice())?;
                    return session.close(channel);
                }
                session.data(channel, data.to_vec())?;
                Ok(())
            }
        }

        fn start_test_server(expected_user: &str, expected_password: &str, expected_key: Option<PublicKey>) -> (String, Arc<Mutex<Option<String>>>, std::thread::JoinHandle<()>) {
            let srv = TestServer { expected_user: expected_user.into(), expected_password: expected_password.into(), expected_key, ..TestServer::default() };
            let seen_term = srv.seen_term.clone();
            let (addr, handle) = start(srv);
            (addr, seen_term, handle)
        }

        fn start(srv: TestServer) -> (String, std::thread::JoinHandle<()>) {
            let (addr_tx, addr_rx) = mpsc::channel();
            let handle = std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
                rt.block_on(async move {
                    let host_key = srv.host_key.clone().unwrap_or_else(new_key);
                    let mut cfg = server::Config::default();
                    cfg.keys.push(host_key);
                    cfg.inactivity_timeout = Some(Duration::from_secs(10));
                    let cfg = Arc::new(cfg);
                    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                    let addr = listener.local_addr().unwrap().to_string();
                    let _ = addr_tx.send(addr);
                    let mut srv = srv;
                    let _ = srv.run_on_socket(cfg, &listener).await;
                });
            });
            let addr = addr_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            (addr, handle)
        }

        fn new_key() -> PrivateKey {
            PrivateKey::random(&mut TestRng, Algorithm::Ed25519).unwrap()
        }

        /// A user at a terminal on a port to `addr`.
        struct User {
            keys: mpsc::Sender<u8>,
            output: mpsc::Receiver<Vec<u8>>,
            shown: Vec<u8>,
            session: std::thread::JoinHandle<()>,
        }

        impl User {
            fn on(addr: &str, known: Known, port: Port) -> User {
                let port = Port { host: addr.into(), protocol: Protocol::Ssh, ..port };
                let (keys, key_rx) = mpsc::channel();
                let (out, output) = mpsc::sync_channel(64);
                let session = std::thread::spawn(move || bridge(&port, known, key_rx, out, Arc::default(), Tap::default()));
                User { keys, output, shown: Vec::new(), session }
            }

            fn sees(&mut self, text: &str) {
                wait_for(&self.output, text, &mut self.shown);
            }

            fn types(&self, text: &str) {
                send_bytes(&self.keys, text.as_bytes());
            }

            /// Everything shown until the session ends by itself.
            fn rest(mut self) -> String {
                while let Ok(b) = self.output.recv_timeout(Duration::from_secs(8)) {
                    self.shown.extend(b);
                }
                self.session.join().unwrap();
                String::from_utf8_lossy(&self.shown).into_owned()
            }

            fn hangs_up(self) {
                drop(self.keys);
                let end = std::time::Instant::now() + Duration::from_secs(8);
                while !self.session.is_finished() {
                    assert!(std::time::Instant::now() < end, "the session goes on without its user");
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }

        #[test]
        fn a_hosts_key_is_told_and_learnt_once_and_another_is_refused() {
            let key = new_key();
            let alice = || Port { ssh_user: "alice".into(), ..Port::default() };
            let host = |host_key| start(TestServer { expected_user: "alice".into(), expected_password: "pw".into(), host_key: Some(host_key), ..TestServer::default() }).0;
            let addr = host(key.clone());
            let (learnt, kept) = mpsc::channel();
            let mut u = User::on(&addr, Known { key: None, learn: Some(Box::new(move |k| learnt.send(k.clone()).unwrap())) }, alice());
            u.sees("Password: ");
            let k = kept.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(k.fingerprint, key.public_key().fingerprint(HashAlg::Sha256).to_string());
            assert!(String::from_utf8_lossy(&u.shown).contains(&k.fingerprint), "the key is told");
            u.hangs_up();
            // The same host is taken without a word.
            let mut u = User::on(&addr, Known { key: Some(k.clone()), learn: None }, alice());
            u.sees("Password: ");
            assert_eq!(String::from_utf8_lossy(&u.shown), "Password: ");
            u.hangs_up();
            // One with another key gets no password.
            let shown = User::on(&host(new_key()), Known { key: Some(k.clone()), learn: None }, alice()).rest();
            assert!(shown.contains("Not connected.") && shown.contains(&k.fingerprint) && !shown.contains("Password"), "{shown}");
        }

        #[test]
        fn a_user_who_hangs_up_on_a_silent_host_ends_the_session() {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let u = User::on(&l.local_addr().unwrap().to_string(), Known::default(), Port::default());
            let _silent = l.accept().unwrap();
            u.hangs_up();
        }

        #[test]
        fn a_host_is_answered_in_its_own_words_with_each_answer_echoed_as_it_says() {
            let (addr, _srv) = start(TestServer { questions: vec![("Badge: ", true, "1108"), ("Code: ", false, "42")], ..TestServer::default() });
            let mut u = User::on(&addr, Known::default(), Port { ssh_user: "ann".into(), ..Port::default() });
            u.sees("Welcome.\r\nAnswer these.\r\nBadge: ");
            u.types("1108\r");
            u.sees("1108\r\nCode: ");
            u.types("42\r");
            u.sees("Code: \r\nSHELL> ");
            u.hangs_up();
        }

        #[test]
        fn a_host_that_wants_a_key_and_then_a_code_gets_both() {
            let key = new_key();
            let (addr, _srv) = start(TestServer { expected_user: "ann".into(), expected_key: Some(key.public_key().clone()), wants_both: true, questions: vec![("Code: ", false, "42")], ..TestServer::default() });
            let pem = key.to_openssh(LineEnding::LF).unwrap().to_string();
            let mut u = User::on(&addr, Known::default(), Port { ssh_user: "ann".into(), ssh_key: PortKey::Pem(pem), ..Port::default() });
            u.sees("Code: ");
            assert!(!String::from_utf8_lossy(&u.shown).contains("failed"), "the key was right");
            u.types("42\r");
            u.sees("SHELL> ");
            u.hangs_up();
        }

        #[test]
        fn what_a_host_sends_after_its_programs_end_is_shown() {
            let (addr, _srv) = start(TestServer { expected_user: "ann".into(), expected_password: "pw".into(), ..TestServer::default() });
            let mut u = User::on(&addr, Known::default(), Port { ssh_user: "ann".into(), ..Port::default() });
            u.sees("Password: ");
            u.types("pw\r");
            u.sees("SHELL> ");
            u.types("q");
            let shown = u.rest();
            assert!(shown.ends_with("SHELL> last words"), "{shown}");
        }

        #[test]
        fn a_line_typed_without_end_is_cut() {
            let (addr, _srv) = start(TestServer { expected_user: "a".repeat(MAX_LINE), expected_password: "pw".into(), ..TestServer::default() });
            let mut u = User::on(&addr, Known::default(), Port::default());
            u.sees("login: ");
            for _ in 0..3 {
                u.types(&"a".repeat(MAX_LINE));
                u.sees("aaa");
            }
            u.types("\r");
            u.sees("Password: ");
            u.types("pw\r");
            u.sees("SHELL> ");
            u.hangs_up();
        }

        #[test]
        fn a_key_that_can_not_be_read_is_told_on_the_terminal() {
            let (addr, _srv) = start(TestServer::default());
            let mut u = User::on(&addr, Known::default(), Port { ssh_user: "ann".into(), ssh_key: PortKey::Unreadable(vec![1]), ..Port::default() });
            u.sees("The port's private key can no longer be read.");
            u.sees("Password: ");
            u.hangs_up();
        }

        #[test]
        fn a_host_known_by_one_kind_of_key_is_asked_for_that_kind_first() {
            let first = |key: &str| config(Some(&HostKey { key: key.into(), fingerprint: String::new() })).preferred.key[0].clone();
            assert!(matches!(first("ssh-rsa AAAA"), Algorithm::Rsa { .. }));
            assert_eq!(first("ecdsa-sha2-nistp256 AAAA").as_str(), "ecdsa-sha2-nistp256");
        }

        fn wait_for(rx: &mpsc::Receiver<Vec<u8>>, needle: &str, acc: &mut Vec<u8>) {
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            while !String::from_utf8_lossy(acc).contains(needle) {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                assert!(!left.is_zero(), "timed out waiting for {needle:?}, got {:?}", String::from_utf8_lossy(acc));
                let chunk = rx.recv_timeout(left).unwrap();
                acc.extend(chunk);
            }
        }

        fn send_bytes(tx: &mpsc::Sender<u8>, s: &[u8]) {
            for &b in s {
                tx.send(b).unwrap();
            }
        }

        #[test]
        fn default_port_is_added_only_when_missing() {
            assert_eq!(address("myhost"), "myhost:22");
            assert_eq!(address("myhost:2222"), "myhost:2222");
            assert_eq!(address("[::1]"), "[::1]:22");
            assert_eq!(address("[::1]:2222"), "[::1]:2222");
            assert_eq!(address("::1"), "[::1]:22");
        }

        #[test]
        fn ssh_public_key_auth_propagates_terminal_type_and_bridges_io() {
            let client_key = PrivateKey::random(&mut TestRng, Algorithm::Ed25519).unwrap();
            let pem = client_key.to_openssh(LineEnding::LF).unwrap().to_string();
            assert!(validate_key(&pem).is_ok());
            assert!(validate_key("not a key").is_err());

            let (addr, seen_term, _srv) = start_test_server("alice", "pw", Some(client_key.public_key().clone()));
            let port = Port {
                name: "SshKey".into(),
                host: addr,
                protocol: Protocol::Ssh,
                terminal_type: "vt220".into(),
                ssh_user: "alice".into(),
                ssh_key: PortKey::Pem(pem),
                ..Port::default()
            };
            let (keys, key_rx) = mpsc::channel();
            let (out, output) = mpsc::sync_channel(64);
            let stats = Arc::new(Statistics::default());
            let s2 = stats.clone();
            let t = std::thread::spawn(move || bridge(&port, Known::default(), key_rx, out, s2, Tap::default()));
            let mut acc = Vec::new();
            wait_for(&output, "SHELL> ", &mut acc);
            send_bytes(&keys, b"hi");
            wait_for(&output, "SHELL> hi", &mut acc);
            assert_eq!(seen_term.lock().unwrap().as_deref(), Some("vt220"));
            drop(keys);
            t.join().unwrap();
            assert_eq!(stats.connections.load(Ordering::Relaxed), 1);
            assert_eq!(stats.in_use.load(Ordering::Relaxed), 0);
            assert_eq!(stats.sent.load(Ordering::Relaxed), 2);
        }

        #[test]
        fn ssh_prompts_for_password_without_echo_and_retries_once() {
            let (addr, _seen_term, _srv) = start_test_server("bob", "secret123", None);
            let port = Port {
                name: "SshPw".into(),
                host: addr,
                protocol: Protocol::Ssh,
                ssh_user: "bob".into(),
                ..Port::default()
            };
            let (keys, key_rx) = mpsc::channel();
            let (out, output) = mpsc::sync_channel(64);
            let t = std::thread::spawn(move || bridge(&port, Known::default(), key_rx, out, Arc::default(), Tap::default()));
            let mut acc = Vec::new();
            wait_for(&output, "Password: ", &mut acc);
            send_bytes(&keys, b"wrong\r");
            wait_for(&output, "Permission denied, please try again.", &mut acc);
            wait_for(&output, "Password: ", &mut acc);
            send_bytes(&keys, b"secret123\r");
            wait_for(&output, "SHELL> ", &mut acc);
            let transcript = String::from_utf8_lossy(&acc);
            assert!(!transcript.contains("wrong"), "password must not echo: {transcript:?}");
            assert!(!transcript.contains("secret123"), "password must not echo: {transcript:?}");
            drop(keys);
            t.join().unwrap();
        }

        #[test]
        fn ssh_prompts_for_login_and_password_when_user_is_blank() {
            let (addr, _seen_term, _srv) = start_test_server("carol", "pw42", None);
            let port = Port {
                name: "SshPrompt".into(),
                host: addr,
                protocol: Protocol::Ssh,
                ..Port::default()
            };
            let (keys, key_rx) = mpsc::channel();
            let (out, output) = mpsc::sync_channel(64);
            let t = std::thread::spawn(move || bridge(&port, Known::default(), key_rx, out, Arc::default(), Tap::default()));
            let mut acc = Vec::new();
            wait_for(&output, "login: ", &mut acc);
            send_bytes(&keys, b"carol\r");
            wait_for(&output, "Password: ", &mut acc);
            send_bytes(&keys, b"pw42\r");
            wait_for(&output, "SHELL> ", &mut acc);
            drop(keys);
            t.join().unwrap();
        }

        #[test]
        fn ssh_prompts_for_passphrase_for_encrypted_private_key() {
            let client_key = PrivateKey::random(&mut TestRng, Algorithm::Ed25519).unwrap();
            let encrypted = client_key.encrypt(&mut TestRng, "my-pass").unwrap();
            let pem = encrypted.to_openssh(LineEnding::LF).unwrap().to_string();
            assert!(validate_key(&pem).is_ok());

            let (addr, _seen_term, _srv) = start_test_server("dave", "pw", Some(client_key.public_key().clone()));
            let port = Port {
                name: "SshEnc".into(),
                host: addr,
                protocol: Protocol::Ssh,
                ssh_user: "dave".into(),
                ssh_key: PortKey::Pem(pem),
                ..Port::default()
            };
            let (keys, key_rx) = mpsc::channel();
            let (out, output) = mpsc::sync_channel(64);
            let t = std::thread::spawn(move || bridge(&port, Known::default(), key_rx, out, Arc::default(), Tap::default()));
            let mut acc = Vec::new();
            wait_for(&output, "Passphrase: ", &mut acc);
            send_bytes(&keys, b"my-pass\r");
            wait_for(&output, "SHELL> ", &mut acc);
            assert!(!String::from_utf8_lossy(&acc).contains("my-pass"), "passphrase must not echo");
            drop(keys);
            t.join().unwrap();
        }
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
pub(crate) fn test_ed25519_pem() -> String {
    use russh::keys::ssh_key::{self, Algorithm, LineEnding};
    use russh::keys::PrivateKey;

    struct Rng;
    impl ssh_key::rand_core::TryRng for Rng {
        type Error = std::convert::Infallible;
        fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
            let mut b = [0u8; 4];
            self.try_fill_bytes(&mut b)?;
            Ok(u32::from_le_bytes(b))
        }
        fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
            let mut b = [0u8; 8];
            self.try_fill_bytes(&mut b)?;
            Ok(u64::from_le_bytes(b))
        }
        fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Self::Error> {
            let _ = getrandom::fill(dest);
            Ok(())
        }
    }
    impl ssh_key::rand_core::TryCryptoRng for Rng {}

    PrivateKey::random(&mut Rng, Algorithm::Ed25519)
        .unwrap()
        .to_openssh(LineEnding::LF)
        .unwrap()
        .to_string()
}

#[cfg(not(target_family = "wasm"))]
pub(crate) use imp::validate_key;
#[cfg(not(target_family = "wasm"))]
pub use imp::bridge;
