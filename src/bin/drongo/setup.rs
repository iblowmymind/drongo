//! Genesis of a new prefix, through the management API with a temporary
//! user and password, shown here and nowhere else; with `--executive`, at the terminal too, whichever is done
//! first.  The server waits for it, and its log says for what.

use drongo::api::setup::{self, Setup, USER};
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
    prefix.log("Genesis", &waiting(tty.is_some(), &setup));
    if let Ok(s) = &setup {
        println!("User: {USER}\nPassword: {}", s.password);
    }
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
            s.finish();
        }
    }
    end
}

/// What the log says a new prefix waits for.  The password is not in it:
/// the log is kept.
fn waiting(terminal: bool, setup: &std::io::Result<Setup>) -> String {
    let say = |s: &Setup| match s.web {
        Some(web) => format!("This prefix is not set up. Open http://{web} in a browser or connect the Drongo Manager to {}", s.addr),
        None => format!("This prefix is not set up. Connect the Drongo Manager to {}", s.addr),
    };
    match (setup, terminal) {
        (Ok(s), false) => format!("{} (or use Drongo with the --executive switch)", say(s)),
        (Ok(s), true) => format!("{}, or answer the questions here.", say(s)),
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
        for entry in ["Management Address", "Web Manager Address"] {
            p.set("Server", entry, "127.0.0.1:0").unwrap();
        }
        p
    }

    #[test]
    fn the_log_of_a_new_prefix_says_where_to_connect_and_never_the_password() {
        let p = prefix("log");
        let s = setup::serve(&p.root).unwrap();
        let password = s.password.clone();
        for terminal in [false, true] {
            assert!(!waiting(terminal, &Ok(setup::serve(&p.root).unwrap())).contains(&password));
        }
        let said = waiting(false, &Ok(s));
        assert!(said.contains("http://127.0.0.1:") && said.ends_with(" (or use Drongo with the --executive switch)"), "{said}");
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
    }
}
