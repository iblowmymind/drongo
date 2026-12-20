//! `drongo <prefix>`: run a Drongo server on a prefix folder, initializing
//! it if it is empty and running genesis on it if it is new.  The server attaches to its Ethernet as the profile
//! says (by default it hosts a NetHub at localhost:3333), runs its active
//! services, takes remote Executives at the profile's Executive Address
//! and management API calls at its Management Address.  On a terminal,
//! the server's own Executive runs on it.
//!
//! `drongo <prefix> --interrupt` starts it at the interrupt before
//! running services, as a Services server answered "Normal startup?"
//! with N: Expunge Service is available until Proceed runs them.
//!
//! `drongo <prefix> --add-token <name> <read|operate|admin>` makes a
//! management API token and prints its secret, for setting up a server
//! without its Executive.

use drongo::api::tokens;
use drongo::exec::{
    term::{Console, Tty},
    Session,
};
use drongo::prefix::Prefix;
use drongo::server::{Server, Startup, LOCAL};
use std::io::IsTerminal;
use std::path::PathBuf;

const USAGE: &str = "\
usage: drongo <prefix> [--interrupt]
       drongo <prefix> --add-token <name> <read|operate|admin>
       drongo --help | --version

Runs the Xerox network services kept in the prefix folder. A new prefix is
set up first by genesis: at this terminal (network number, server name,
first administrator), or through the management API with the setup token
printed here. The prefix's profile says where the server attaches
(by default it hosts a NetHub at localhost:3333), where remote Executives
connect (drongo-executive <host:port>) and where the management API
listens. On a terminal, the server's own Executive runs here; Ctrl-\\ stops
the server.

--interrupt starts with no service run (Interrupt before running services):
Expunge Service is available, and Proceed runs the active services.
--add-token makes a management API token and prints its secret.
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (root, token, startup) = match args.as_slice() {
        [flag] if flag == "-h" || flag == "--help" => {
            print!("{USAGE}");
            return;
        }
        [flag] if flag == "-V" || flag == "--version" => {
            println!("drongo {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        [root] if !root.starts_with('-') => (root, None, Startup::Normal),
        [root, flag] if flag == "--interrupt" && !root.starts_with('-') => (root, None, Startup::Interrupted),
        [root, flag, name, scope] if flag == "--add-token" && !root.starts_with('-') => (root, Some((name, scope)), Startup::Normal),
        _ => {
            eprint!("{USAGE}");
            std::process::exit(2);
        }
    };
    let root = PathBuf::from(root);
    let prefix = match Prefix::open(&root) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("drongo: {}: {e}", root.display());
            std::process::exit(1);
        }
    };
    if let Some((name, scope)) = token {
        let Some(scope) = tokens::Scope::parse(scope) else {
            eprintln!("drongo: the scope is read, operate or admin");
            std::process::exit(2);
        };
        match tokens::create(&prefix.config, name, scope) {
            Ok(secret) => println!("{secret}"),
            Err(r) => {
                eprintln!("drongo: {}", r.message());
                std::process::exit(1);
            }
        }
        return;
    }
    let tty = Tty::open();
    let prefix = if drongo::genesis::done(&prefix) {
        prefix
    } else {
        drop(prefix);
        genesis(&root, tty.as_ref());
        match Prefix::open(&root) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("drongo: {}: {e}", root.display());
                std::process::exit(1);
            }
        }
    };
    let server = match Server::start_with(prefix, startup) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("drongo: {}: {e}", root.display());
            std::process::exit(1);
        }
    };
    server.allow_stop();
    print!("{}", server.herald());
    println!("Prefix: {}", root.display());
    println!("Network: {}", server.attachment());
    if server.held() {
        println!("Interrupted before running services: Proceed runs them.");
    }
    match server.serve_executives() {
        Ok(a) => println!("Executive: telnet {a}"),
        Err(e) => println!("Executive: not listening ({e})"),
    }
    match server.serve_its() {
        Ok(a) => println!("Interactive Terminal Service: telnet {a}"),
        Err(e) => println!("Interactive Terminal Service: not listening ({e})"),
    }
    match drongo::api::serve(&server) {
        Ok(a) => println!("Management: http://{a}/rpc"),
        Err(e) => println!("Management: not listening ({e})"),
    }
    // Stop Server in any Executive: end the local one (which puts the
    // terminal back) or, with none, the process.
    let flags = tty.as_ref().map(|t| (t.quit.clone(), t.cancel.clone()));
    let watched = server.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(200));
        if watched.stop_requested() {
            match &flags {
                Some((quit, cancel)) => {
                    quit.store(true, std::sync::atomic::Ordering::SeqCst);
                    cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                }
                None => std::process::exit(0),
            }
            return;
        }
    });
    if let Some(mut t) = tty {
        println!("Ctrl-\\ stops the server.");
        let quit = t.quit.clone();
        Session::new(server.clone(), &mut t, LOCAL.into(), false).run();
        if quit.load(std::sync::atomic::Ordering::SeqCst) {
            drop(t);
            println!();
            std::process::exit(0);
        }
    } else if std::io::stdin().is_terminal() {
        let mut term = Console::new(std::io::stdin().lock(), std::io::stdout());
        Session::new(server.clone(), &mut term, LOCAL.into(), false).run();
    }
    loop {
        std::thread::park();
    }
}

/// Set up a new prefix: genesis at the terminal, or through the
/// management API with the setup token, whichever is done first.
fn genesis(root: &std::path::Path, tty: Option<&Tty>) {
    use std::sync::atomic::Ordering;
    let setup = match drongo::api::setup::serve(root) {
        Ok(s) => {
            println!("This prefix is new: genesis sets it up.");
            println!("Management: http://{}/rpc (setup token {}, also in {})", s.addr, s.token, root.join(drongo::api::setup::TOKEN_FILE).display());
            Some(s)
        }
        Err(e) => {
            println!("Management: not listening ({e}); genesis is done here.");
            None
        }
    };
    let done = || setup.as_ref().is_some_and(|s| s.done.load(Ordering::SeqCst));
    let dialog = tty.map(|t| {
        let mut term = t.share();
        let (cancel, quit) = (term.cancel.clone(), term.quit.clone());
        let root = root.to_path_buf();
        let h = std::thread::spawn(move || Prefix::open(&root).is_ok_and(|p| drongo::genesis::dialog(&p, &mut term).is_ok()));
        (h, cancel, quit)
    });
    if dialog.is_none() && setup.is_none() {
        eprintln!("drongo: {}: not set up, and there is no terminal or management address to set it up from", root.display());
        std::process::exit(1);
    }
    let mut dialog = dialog;
    loop {
        if done() {
            if let Some((h, cancel, _)) = dialog.take() {
                cancel.store(true, Ordering::SeqCst);
                let _ = h.join();
                println!("\r\nGenesis was done through the management API.");
            }
            break;
        }
        if dialog.as_ref().is_some_and(|(h, _, _)| h.is_finished()) {
            let (h, _, quit) = dialog.take().expect("dialog");
            if h.join().unwrap_or(false) {
                if let Some(s) = &setup {
                    drongo::api::setup::finish(root, s);
                }
                break;
            }
            if quit.load(Ordering::SeqCst) {
                std::process::exit(0);
            }
            if setup.is_none() {
                std::process::exit(1);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if let Some(s) = setup {
        s.close();
    }
}
