//! What `drongo` does with the terminal it is started on (needs `script`
//! and `timeout`, so Linux only).
#![cfg(target_os = "linux")]

use drongo::prefix::Prefix;
use std::process::{Command, Stdio};

/// What `drongo` shows on a terminal for a new prefix, stopped after a
/// moment.
fn new_prefix(tag: &str, flags: &str) -> String {
    let d = std::env::temp_dir().join(format!("drongo-terminal-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Prefix::open(&d).unwrap().set("Server", "Management Address", "127.0.0.1:0").unwrap();
    let cmd = format!("timeout --foreground -s TERM 2 '{}' '{}' {flags}", env!("CARGO_BIN_EXE_drongo"), d.display());
    let o = Command::new("script").args(["-qec", &cmd, "/dev/null"]).stdin(Stdio::null()).output().unwrap();
    let _ = std::fs::remove_dir_all(&d);
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn genesis_asks_on_the_terminal_only_with_executive() {
    const ASKS: &str = "Is this the first server on the network?";
    let plain = new_prefix("plain", "");
    assert!(plain.contains("This prefix is not set up.") && plain.contains("setup-token"), "{plain}");
    assert!(!plain.contains(ASKS), "{plain}");
    let executive = new_prefix("executive", "--executive");
    assert!(executive.contains(ASKS), "{executive}");
}
