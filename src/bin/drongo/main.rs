//! `drongo <prefix>`: run a Drongo server on a prefix folder, initializing
//! it if it is empty and waiting for genesis if it is new.  The server
//! attaches to its Ethernet as the profile says (by default it hosts a
//! NetHub at localhost:3333), runs its active services, takes remote
//! Executives at the profile's Executive Address and management API calls
//! at its Management Address.
//!
//! What it prints is its server log, as Show Server Log gives it ([`events`]), so it
//! runs as a service as it is; `--executive` runs the server's own
//! Executive on the terminal instead.  SIGTERM, SIGINT and Stop Server
//! shut it down in order.
//!
//! `drongo <prefix> --interrupt` starts it at the interrupt before
//! running services, as a Services server answered "Normal startup?"
//! with N: Expunge Service is available until Proceed runs them.
//!
//! `drongo <prefix> --add-token <name> <read|operate|admin>` makes a
//! management API token and prints its secret, for setting up a server
//! without its Executive.
//!
//! Rule: nothing secret (a password, a token) goes in the server log or
//! out with the events, which a journal keeps; say which file holds it.

mod events;
mod setup;

use drongo::api::tokens;
use drongo::exec::{
    term::{Console, Term, Tty},
    Session,
};
use drongo::prefix::Prefix;
use drongo::server::{Server, Startup, LOCAL};
use events::Events;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const USAGE: &str = "\
usage: drongo <prefix> [--executive] [--interrupt]
       drongo <prefix> --add-token <name> <read|operate|admin>
       drongo --help | --version

Runs the Xerox network services kept in the prefix folder and prints the
server log as it is written. A new prefix is set up first by genesis: at
this terminal (network number, server name, first administrator), or from
the Drongo Manager with the setup token kept in <prefix>/setup-token. The
prefix's profile says where the server attaches (by default it hosts a
NetHub at localhost:3333), where remote Executives connect
(drongo-executive <host:port>, or Telnet) and where the management API
listens. Ctrl-C or SIGTERM stops the server.

--executive runs the server's own Executive on this terminal in place of
the log; Ctrl-\\ stops the server.
--interrupt starts with no service run (Interrupt before running services):
Expunge Service is available, and Proceed runs the active services.
--add-token makes a management API token and prints its secret.
";

/// How long an Executive told to end is waited for.
const EXECUTIVE_END: Duration = Duration::from_secs(5);
/// How often what may stop the server is looked at.
const LOOK: Duration = Duration::from_millis(200);

/// What the server's own terminal shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    /// The server log, as it is written.
    Events,
    /// The server's own Executive.
    Executive,
}

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Version,
    Run { root: PathBuf, startup: Startup, shows: Shows },
    AddToken { root: PathBuf, name: String, scope: String },
}

/// Read the command line; None if it makes no sense.
fn parse(args: &[String]) -> Option<Command> {
    let (first, rest) = args.split_first()?;
    match (first.as_str(), rest) {
        ("-h" | "--help", []) => return Some(Command::Help),
        ("-V" | "--version", []) => return Some(Command::Version),
        (root, _) if root.starts_with('-') => return None,
        _ => {}
    }
    let root = PathBuf::from(first);
    if let [flag, name, scope] = rest {
        if flag == "--add-token" {
            return Some(Command::AddToken { root, name: name.clone(), scope: scope.clone() });
        }
    }
    let (mut startup, mut shows) = (Startup::Normal, Shows::Events);
    for flag in rest {
        match flag.as_str() {
            "--interrupt" => startup = Startup::Interrupted,
            "--executive" => shows = Shows::Executive,
            _ => return None,
        }
    }
    Some(Command::Run { root, startup, shows })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (root, done) = match parse(&args) {
        None => {
            eprint!("{USAGE}");
            return ExitCode::from(2);
        }
        Some(Command::Help) => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some(Command::Version) => {
            println!("drongo {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some(Command::AddToken { root, name, scope }) => {
            let r = add_token(&root, &name, &scope);
            (root, r)
        }
        Some(Command::Run { root, startup, shows }) => {
            let r = run(&root, startup, shows);
            (root, r)
        }
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("drongo: {}: {e}", root.display());
            ExitCode::FAILURE
        }
    }
}

fn add_token(root: &Path, name: &str, scope: &str) -> Result<(), String> {
    let scope = tokens::Scope::parse(scope).ok_or("the scope is read, operate or admin")?;
    let prefix = Prefix::open(root).map_err(|e| e.to_string())?;
    println!("{}", tokens::create(&prefix.config, name, scope).map_err(|r| r.message())?);
    Ok(())
}

/// A flag SIGTERM and SIGINT set, for an orderly stop; a second signal
/// ends the process at once.
fn stop_signals() -> std::io::Result<Arc<AtomicBool>> {
    use signal_hook::{consts, flag};
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [consts::SIGTERM, consts::SIGINT] {
        flag::register_conditional_shutdown(signal, 1, stop.clone())?;
        flag::register(signal, stop.clone())?;
    }
    Ok(stop)
}

/// Run the server on the prefix at `root` until it is told to stop.
fn run(root: &Path, startup: Startup, shows: Shows) -> Result<(), String> {
    if shows == Shows::Executive && !std::io::stdin().is_terminal() {
        return Err("--executive needs a terminal on standard input".into());
    }
    let stop = stop_signals().map_err(|e| e.to_string())?;
    let prefix = Prefix::open(root).map_err(|e| e.to_string())?;
    let events = Arc::new(Events::to_stdout());
    let shown = events.clone();
    prefix.watch_log(move |time, source, message| shown.show(time, source, message));
    let set_up = drongo::genesis::done(&prefix);
    // The terminal is taken for the Executive, or while genesis asks.
    let tty = if set_up && shows == Shows::Events { None } else { Tty::open() };
    if !set_up {
        match setup::run(&prefix, tty.as_ref(), &stop)? {
            setup::End::Done => {}
            setup::End::Stopped => return Ok(()),
        }
    }
    prefix.log("Server", &format!("Drongo {} starting on {}.", env!("CARGO_PKG_VERSION"), root.display()));
    let server = Server::start_with(prefix, startup).map_err(|e| e.to_string())?;
    server.allow_stop();
    announce(&server);
    let local = match shows {
        Shows::Events => {
            drop(tty);
            None
        }
        Shows::Executive => Some(LocalExecutive::start(&server, tty, &events).map_err(|e| e.to_string())?),
    };
    while !stop.load(Ordering::SeqCst) && !server.stop_requested() && !local.as_ref().is_some_and(LocalExecutive::quit) {
        std::thread::sleep(LOOK);
    }
    if let Some(l) = local {
        l.end();
    }
    server.shut_down();
    Ok(())
}

/// Start listening, and log what the server is and where it is reached.
fn announce(server: &Arc<Server>) {
    let log = |m: String| server.log("Server", &m);
    log(format!("Server Name: {}", server.name()));
    log(format!("Network: {}", server.attachment()));
    if server.held() {
        log("Interrupted before running services: Proceed runs them.".into());
    } else {
        let run: Vec<&str> = server.contexts().iter().map(|s| s.name()).collect();
        log(if run.is_empty() { "No service is enabled.".into() } else { format!("Services started: {}.", run.join(", ")) });
    }
    let at = |what: &str, scheme: &str, r: std::io::Result<std::net::SocketAddr>| {
        log(match r {
            Ok(a) => format!("{what}: {scheme}{a}"),
            Err(e) => format!("{what}: not listening ({e})"),
        });
    };
    at("Executive", "telnet ", server.serve_executives());
    at("Interactive Terminal Service", "telnet ", server.serve_its());
    at("Management", "http://", drongo::api::serve(server));
}

/// The server's own Executive, on the process's terminal.
struct LocalExecutive {
    thread: JoinHandle<()>,
    /// The terminal's flags; None for a line-at-a-time console, whose
    /// reader can't be ended and has nothing to put back.
    tty: Option<TtyFlags>,
}

struct TtyFlags {
    cancel: Arc<AtomicBool>,
    quit: Arc<AtomicBool>,
}

impl LocalExecutive {
    /// Run the Executive on `tty`, or on standard input a line at a time
    /// where there is no raw terminal.  Events are not shown meanwhile.
    fn start(server: &Arc<Server>, tty: Option<Tty>, events: &Arc<Events>) -> std::io::Result<LocalExecutive> {
        let flags = tty.as_ref().map(|t| TtyFlags { cancel: t.cancel.clone(), quit: t.quit.clone() });
        let (server, events) = (server.clone(), events.clone());
        events.pause();
        let thread = std::thread::Builder::new().name("local executive".into()).spawn(move || {
            let mut term: Box<dyn Term> = match tty {
                Some(t) => {
                    println!("Ctrl-\\ stops the server.");
                    Box::new(t)
                }
                None => Box::new(Console::new(std::io::BufReader::new(std::io::stdin()), std::io::stdout())),
            };
            let _ = term.put(&server.herald());
            Session::new(server, term.as_mut(), LOCAL.into(), false).run();
            // The terminal is put back before anything else is shown.
            drop(term);
            println!();
            events.resume();
        })?;
        Ok(LocalExecutive { thread, tty: flags })
    }

    /// Whether Ctrl-\ was typed on it.
    fn quit(&self) -> bool {
        self.tty.as_ref().is_some_and(|t| t.quit.load(Ordering::SeqCst))
    }

    /// End it, so that the terminal is put back.
    fn end(self) {
        let Some(t) = &self.tty else { return };
        t.cancel.store(true, Ordering::SeqCst);
        let until = Instant::now() + EXECUTIVE_END;
        while !self.thread.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[cfg(test)]
mod tests;
