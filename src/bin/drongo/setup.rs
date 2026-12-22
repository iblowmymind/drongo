//! Genesis of a new prefix, through the management API with the setup
//! token; with `--executive`, at the terminal too, whichever is done
//! first.  The server waits for it, and its log says for what.

use drongo::api::setup::{self, Setup, TOKEN_FILE};
use drongo::exec::term::Tty;
use drongo::genesis;
use drongo::prefix::Prefix;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// How the wait for genesis ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    /// Told to stop first.
    Stopped,
}

/// Wait until the prefix is set up, or `stop` is set.
pub fn run(prefix: &Prefix, tty: Option<&Tty>, stop: &AtomicBool) -> Result<End, String> {
    let setup = setup::serve(&prefix.root);
    prefix.log("Genesis", &waiting(prefix, tty.is_some(), &setup));
    if let (Err(e), None) = (&setup, tty) {
        return Err(format!("not set up, and the management address is not listening ({e})"));
    }
    let end = std::thread::scope(|scope| {
        let dialog = tty.map(|t| {
            let mut term = t.share();
            let cancel = term.cancel.clone();
            (scope.spawn(move || genesis::dialog(prefix, &mut term).is_ok()), cancel)
        });
        let end = loop {
            // Asked of the prefix, so genesis from another process counts.
            if genesis::done(prefix) {
                break Ok(End::Done);
            }
            if stop.load(Ordering::SeqCst) || tty.is_some_and(|t| t.quit.load(Ordering::SeqCst)) {
                break Ok(End::Stopped);
            }
            if setup.is_err() && dialog.as_ref().is_some_and(|(h, _)| h.is_finished()) {
                break Err("not set up: the terminal went away".to_string());
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        // A dialog that finished genesis itself has a last line to print.
        if let Some((h, cancel)) = dialog {
            std::thread::sleep(Duration::from_millis(100));
            cancel.store(true, Ordering::SeqCst);
            if !h.join().unwrap_or(false) {
                println!();
            }
        }
        end
    });
    if let Ok(s) = setup {
        if end == Ok(End::Done) {
            setup::finish(&prefix.root, &s);
        }
        s.close();
    }
    end
}

/// What the log says a new prefix waits for: never the setup token, only
/// where it is kept.
fn waiting(prefix: &Prefix, terminal: bool, setup: &std::io::Result<Setup>) -> String {
    let token = prefix.root.join(TOKEN_FILE);
    let token = std::path::absolute(&token).unwrap_or(token);
    match (setup, terminal) {
        (Ok(s), false) => format!("This prefix is not set up. Connect the Drongo Manager to {} with the setup token in {} (or use Drongo with the --executive switch)", s.addr, token.display()),
        (Ok(s), true) => format!("This prefix is not set up. Connect the Drongo Manager to {} with the setup token in {}, or answer the questions here.", s.addr, token.display()),
        (Err(e), false) => format!("This prefix is not set up, and the management address is not listening ({e}): use Drongo with the --executive switch."),
        (Err(e), true) => format!("This prefix is not set up, and the management address is not listening ({e}): answer the questions here."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefix(tag: &str) -> Prefix {
        let d = std::env::temp_dir().join(format!("drongo-wait-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = Prefix::open(&d).unwrap();
        p.set("Server", "Management Address", "127.0.0.1:0").unwrap();
        p
    }

    #[test]
    fn a_new_prefix_without_a_terminal_says_where_its_setup_token_is_and_never_the_token() {
        let p = prefix("log");
        let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = lines.clone();
        p.watch_log(move |_, _, m| kept.lock().unwrap().push(m.to_string()));
        let stop = AtomicBool::new(false);
        let token = std::thread::scope(|s| {
            let h = s.spawn(|| run(&p, None, &stop));
            while lines.lock().unwrap().is_empty() {
                std::thread::sleep(Duration::from_millis(10));
            }
            let token = std::fs::read_to_string(p.root.join(TOKEN_FILE)).unwrap();
            stop.store(true, Ordering::SeqCst);
            assert_eq!(h.join().unwrap(), Ok(End::Stopped));
            token
        });
        let said = lines.lock().unwrap().join("\n");
        assert!(said.ends_with("setup-token (or use Drongo with the --executive switch)"), "{said}");
        assert!(!said.contains(token.trim()), "{said}");
    }

    #[test]
    fn genesis_done_by_another_process_ends_the_wait() {
        let p = prefix("elsewhere");
        let stop = AtomicBool::new(false);
        std::thread::scope(|s| {
            let h = s.spawn(|| run(&p, None, &stop));
            Prefix::open(&p.root).unwrap().set("Server", "Server Name", "Lark:Drongo:Xerox").unwrap();
            assert_eq!(h.join().unwrap(), Ok(End::Done));
        });
        assert!(!p.root.join(TOKEN_FILE).exists());
    }
}
