//! SSH transport for asynchronous terminal emulation ports.
//!
//! Supports public-key authentication (including passphrase-protected keys),
//! password authentication, and keyboard-interactive authentication.  Any
//! missing username, key passphrase, or password is requested interactively
//! over the terminal stream without echoing secrets.

#[cfg(target_family = "wasm")]
use super::{Port, Statistics};
#[cfg(target_family = "wasm")]
use std::sync::{mpsc, Arc};

#[cfg(target_family = "wasm")]
pub(crate) fn validate_key(_pem: &str) -> Result<(), String> {
    Err("SSH is not available in this build.".into())
}

#[cfg(target_family = "wasm")]
pub fn bridge(_port: &Port, _keys: mpsc::Receiver<u8>, out: mpsc::Sender<Vec<u8>>, _stats: Arc<Statistics>, _tap: crate::cms::Tap) {
    let _ = out.send(b"\r\nSSH is not available in this build.\r\n".to_vec());
}

#[cfg(not(target_family = "wasm"))]
mod imp {
    use super::super::{Port, Statistics, MAX_ADDRESSES, MAX_SSH_KEY};
    use crate::cms::Tap;
    use russh::client::{self, AuthResult, Config, Handle, KeyboardInteractiveAuthResponse};
    use russh::keys::{decode_secret_key, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
    use russh::ChannelMsg;
    use std::net::ToSocketAddrs;
    use std::sync::atomic::Ordering;
    use std::sync::{mpsc, Arc};
    use std::time::Duration;
    use tokio::net::TcpStream;
    use tokio::sync::mpsc as tmpsc;

    const MAX_AUTH_ATTEMPTS: usize = 3;
    const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

    struct ClientHandler;

    impl client::Handler for ClientHandler {
        type Error = russh::Error;

        async fn check_server_key(&mut self, _server_public_key: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
            // Asynchronous terminal ports do not yet store known_hosts entries.
            Ok(true)
        }
    }

    /// Parse `host` or `host:port` (including `[ipv6]` / `[ipv6]:port`),
    /// defaulting to SSH port 22 when no port is given.
    pub(crate) fn address_with_default_port(host: &str) -> String {
        let host = host.trim();
        if host.is_empty() {
            return String::new();
        }
        if let Some(rest) = host.strip_prefix('[') {
            if let Some((_, after)) = rest.split_once(']') {
                if after.starts_with(':') {
                    return host.to_string();
                }
                return format!("{host}:22");
            }
        }
        if host.matches(':').count() == 1 {
            host.to_string()
        } else if host.contains(':') {
            format!("[{host}]:22")
        } else {
            format!("{host}:22")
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

    fn send(out: &mpsc::Sender<Vec<u8>>, bytes: &[u8]) -> bool {
        out.send(bytes.to_vec()).is_ok()
    }

    /// Read one line from the terminal stream, optionally echoing typed
    /// characters.  Returns `None` on EOF, Ctrl-C, or Ctrl-D on an empty line.
    async fn read_line(rx: &mut tmpsc::UnboundedReceiver<u8>, skip_lf: &mut bool, out: &mpsc::Sender<Vec<u8>>, prompt: &str, echo: bool) -> Option<String> {
        if !send(out, prompt.as_bytes()) {
            return None;
        }
        let mut buf: Vec<u8> = Vec::new();
        loop {
            let b = rx.recv().await?;
            if *skip_lf {
                *skip_lf = false;
                if b == b'\n' {
                    continue;
                }
            }
            match b {
                b'\r' => {
                    *skip_lf = true;
                    let _ = send(out, b"\r\n");
                    return Some(String::from_utf8_lossy(&buf).into_owned());
                }
                b'\n' => {
                    let _ = send(out, b"\r\n");
                    return Some(String::from_utf8_lossy(&buf).into_owned());
                }
                0x08 | 0x7f => {
                    if !buf.is_empty() {
                        buf.pop();
                        if echo {
                            let _ = send(out, b"\x08 \x08");
                        }
                    }
                }
                0x03 => {
                    let _ = send(out, b"^C\r\n");
                    return None;
                }
                0x04 if buf.is_empty() => {
                    let _ = send(out, b"\r\n");
                    return None;
                }
                0x20..=0x7e => {
                    buf.push(b);
                    if echo && !send(out, &[b]) {
                        return None;
                    }
                }
                _ => {}
            }
        }
    }

    async fn connect(host: &str) -> Option<TcpStream> {
        let addr = address_with_default_port(host);
        if addr.is_empty() {
            return None;
        }
        let addrs: Vec<_> = addr.to_socket_addrs().ok()?.take(MAX_ADDRESSES).collect();
        for a in addrs {
            if let Ok(Ok(stream)) = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(a)).await {
                let _ = stream.set_nodelay(true);
                return Some(stream);
            }
        }
        None
    }

    async fn authenticate(handle: &mut Handle<ClientHandler>, port: &Port, rx: &mut tmpsc::UnboundedReceiver<u8>, out: &mpsc::Sender<Vec<u8>>) -> bool {
        let mut skip_lf = false;
        let user = if !port.ssh_user.trim().is_empty() {
            port.ssh_user.trim().to_string()
        } else {
            loop {
                let Some(u) = read_line(rx, &mut skip_lf, out, "login: ", true).await else { return false };
                let u = u.trim().to_string();
                if !u.is_empty() {
                    break u;
                }
            }
        };

        if !port.ssh_key.is_empty() {
            let key = match decode_secret_key(&port.ssh_key, None) {
                Ok(k) => Some(k),
                Err(russh::keys::Error::KeyIsEncrypted) => {
                    let mut unlocked = None;
                    for _ in 0..MAX_AUTH_ATTEMPTS {
                        let Some(pass) = read_line(rx, &mut skip_lf, out, "Passphrase: ", false).await else { return false };
                        match decode_secret_key(&port.ssh_key, Some(&pass)) {
                            Ok(k) => {
                                unlocked = Some(k);
                                break;
                            }
                            Err(_) => {
                                let _ = send(out, b"Bad passphrase, try again.\r\n");
                            }
                        }
                    }
                    unlocked
                }
                Err(e) => {
                    let _ = send(out, format!("\r\nCould not read private key: {e}\r\n").as_bytes());
                    None
                }
            };
            if let Some(key) = key {
                let hash_alg = handle.best_supported_rsa_hash().await.ok().flatten().flatten();
                let key = PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg);
                match handle.authenticate_publickey(&user, key).await {
                    Ok(AuthResult::Success) => return true,
                    Ok(AuthResult::Failure { .. }) => {
                        let _ = send(out, b"\r\nPublic key authentication failed.\r\n");
                    }
                    Err(e) => {
                        let _ = send(out, format!("\r\nSSH authentication error: {e}\r\n").as_bytes());
                        return false;
                    }
                }
            }
        }

        for attempt in 0..MAX_AUTH_ATTEMPTS {
            let Some(password) = read_line(rx, &mut skip_lf, out, "Password: ", false).await else { return false };
            if matches!(handle.authenticate_password(&user, &password).await, Ok(AuthResult::Success)) {
                return true;
            }
            if let Ok(mut resp) = handle.authenticate_keyboard_interactive_start(&user, None).await {
                loop {
                    match resp {
                        KeyboardInteractiveAuthResponse::Success => return true,
                        KeyboardInteractiveAuthResponse::Failure { .. } => break,
                        KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => {
                            let answers: Vec<String> = prompts
                                .iter()
                                .map(|_| password.clone())
                                .collect();
                            match handle.authenticate_keyboard_interactive_respond(answers).await {
                                Ok(next) => resp = next,
                                Err(_) => break,
                            }
                        }
                    }
                }
            }
            if attempt + 1 < MAX_AUTH_ATTEMPTS {
                let _ = send(out, b"Permission denied, please try again.\r\n");
            }
        }
        let _ = send(out, b"Permission denied.\r\n");
        false
    }

    async fn run(port: Port, mut rx: tmpsc::UnboundedReceiver<u8>, out: mpsc::Sender<Vec<u8>>, stats: Arc<Statistics>, tap: Tap) {
        let Some(stream) = connect(&port.host).await else {
            let _ = send(&out, b"\r\nmedium connection failed (bad phone number or no answer)\r\n");
            return;
        };
        let config = Arc::new(Config::default());
        let mut handle = match client::connect_stream(config, stream, ClientHandler).await {
            Ok(h) => h,
            Err(e) => {
                let _ = send(&out, format!("\r\nSSH connection failed: {e}\r\n").as_bytes());
                return;
            }
        };
        if !authenticate(&mut handle, &port, &mut rx, &out).await {
            let _ = handle.disconnect(russh::Disconnect::ByApplication, "", "en").await;
            return;
        }
        let mut channel = match handle.channel_open_session().await {
            Ok(c) => c,
            Err(e) => {
                let _ = send(&out, format!("\r\nSSH session failed: {e}\r\n").as_bytes());
                let _ = handle.disconnect(russh::Disconnect::ByApplication, "", "en").await;
                return;
            }
        };
        let term = if port.terminal_type.is_empty() { "vt100" } else { port.terminal_type.as_str() };
        if let Err(e) = channel.request_pty(false, term, 80, 24, 0, 0, &[]).await {
            let _ = send(&out, format!("\r\nSSH PTY request failed: {e}\r\n").as_bytes());
            let _ = handle.disconnect(russh::Disconnect::ByApplication, "", "en").await;
            return;
        }
        if let Err(e) = channel.request_shell(false).await {
            let _ = send(&out, format!("\r\nSSH shell request failed: {e}\r\n").as_bytes());
            let _ = handle.disconnect(russh::Disconnect::ByApplication, "", "en").await;
            return;
        }

        stats.connections.fetch_add(1, Ordering::Relaxed);
        stats.in_use.store(1, Ordering::Relaxed);

        loop {
            tokio::select! {
                key = rx.recv() => {
                    let Some(k) = key else {
                        let _ = channel.eof().await;
                        break;
                    };
                    let mut buf = vec![k];
                    while let Ok(next) = rx.try_recv() {
                        buf.push(next);
                        if buf.len() >= 1024 {
                            break;
                        }
                    }
                    stats.sent.fetch_add(buf.len() as u64, Ordering::Relaxed);
                    tap.put(&buf);
                    if channel.data(&buf[..]).await.is_err() {
                        break;
                    }
                }
                msg = channel.wait() => {
                    match msg {
                        Some(ChannelMsg::Data { data }) | Some(ChannelMsg::ExtendedData { data, .. }) => {
                            let bytes = data.to_vec();
                            stats.received.fetch_add(bytes.len() as u64, Ordering::Relaxed);
                            tap.get(&bytes);
                            if !bytes.is_empty() && !send(&out, &bytes) {
                                break;
                            }
                        }
                        Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | Some(ChannelMsg::ExitStatus { .. }) | None => break,
                        Some(_) => {}
                    }
                }
            }
        }

        stats.in_use.store(0, Ordering::Relaxed);
        let _ = handle.disconnect(russh::Disconnect::ByApplication, "", "en").await;
    }

    pub fn bridge(port: &Port, keys: mpsc::Receiver<u8>, out: mpsc::Sender<Vec<u8>>, stats: Arc<Statistics>, tap: Tap) {
        let port = port.clone();
        let (tx, rx) = tmpsc::unbounded_channel();
        let fwd = std::thread::spawn(move || {
            while let Ok(b) = keys.recv() {
                if tx.send(b).is_err() {
                    break;
                }
            }
        });
        match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(rt) => rt.block_on(run(port, rx, out, stats, tap)),
            Err(e) => {
                let _ = send(&out, format!("\r\nSSH runtime error: {e}\r\n").as_bytes());
            }
        }
        drop(fwd);
    }

    #[cfg(test)]
    mod tests {
        use super::super::super::Protocol;
        use super::*;
        use russh::keys::ssh_key::{self, Algorithm, LineEnding};
        use russh::keys::{PrivateKey, PublicKey};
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

        #[derive(Clone)]
        struct TestServer {
            expected_user: String,
            expected_password: String,
            expected_key: Option<PublicKey>,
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
                    Ok(Auth::Accept)
                } else {
                    Ok(Auth::Reject { proceed_with_methods: None, partial_success: false })
                }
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
                session.data(channel, data.to_vec())?;
                Ok(())
            }
        }

        fn start_test_server(expected_user: &str, expected_password: &str, expected_key: Option<PublicKey>) -> (String, Arc<Mutex<Option<String>>>, std::thread::JoinHandle<()>) {
            let seen_term = Arc::new(Mutex::new(None));
            let srv = TestServer {
                expected_user: expected_user.into(),
                expected_password: expected_password.into(),
                expected_key,
                seen_term: seen_term.clone(),
            };
            let (addr_tx, addr_rx) = mpsc::channel();
            let handle = std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
                rt.block_on(async move {
                    let host_key = PrivateKey::random(&mut TestRng, Algorithm::Ed25519).unwrap();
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
            (addr, seen_term, handle)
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
            assert_eq!(address_with_default_port("myhost"), "myhost:22");
            assert_eq!(address_with_default_port("myhost:2222"), "myhost:2222");
            assert_eq!(address_with_default_port("[::1]"), "[::1]:22");
            assert_eq!(address_with_default_port("[::1]:2222"), "[::1]:2222");
            assert_eq!(address_with_default_port("::1"), "[::1]:22");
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
                ssh_key: pem,
                ..Port::default()
            };
            let (keys, key_rx) = mpsc::channel();
            let (out, output) = mpsc::channel();
            let stats = Arc::new(Statistics::default());
            let s2 = stats.clone();
            let t = std::thread::spawn(move || bridge(&port, key_rx, out, s2, Tap::default()));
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
            let (out, output) = mpsc::channel();
            let t = std::thread::spawn(move || bridge(&port, key_rx, out, Arc::default(), Tap::default()));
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
            let (out, output) = mpsc::channel();
            let t = std::thread::spawn(move || bridge(&port, key_rx, out, Arc::default(), Tap::default()));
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
                ssh_key: pem,
                ..Port::default()
            };
            let (keys, key_rx) = mpsc::channel();
            let (out, output) = mpsc::channel();
            let t = std::thread::spawn(move || bridge(&port, key_rx, out, Arc::default(), Tap::default()));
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
