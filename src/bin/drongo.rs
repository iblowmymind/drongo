//! `drongo <prefix>`: run a Drongo server on a prefix folder, initializing
//! it if it is empty.  The server attaches to its Ethernet as the profile
//! says (by default it hosts a NetHub at localhost:3333), runs its active
//! services, takes remote Executives at the profile's Executive Address
//! and management API calls at its Management Address.  On a terminal,
//! the server's own Executive runs on it.
//!
//! `drongo <prefix> --add-token <name> <read|operate|admin>` makes a
//! management API token and prints its secret, for setting up a server
//! without its Executive.

use drongo::api::tokens;
use drongo::exec::{term::Console, Session};
use drongo::prefix::Prefix;
use drongo::server::{Server, LOCAL};
use std::io::IsTerminal;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (root, token) = match args.as_slice() {
        [root] => (root, None),
        [root, flag, name, scope] if flag == "--add-token" => (root, Some((name, scope))),
        _ => {
            eprintln!("usage: drongo <prefix> [--add-token <name> <read|operate|admin>]");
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
    let server = match Server::start(prefix) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("drongo: {}: {e}", root.display());
            std::process::exit(1);
        }
    };
    print!("{}", server.herald());
    println!("Prefix: {}", root.display());
    println!("Network: {}", server.attachment());
    match server.serve_executives() {
        Ok(a) => println!("Executive: telnet {a}"),
        Err(e) => println!("Executive: not listening ({e})"),
    }
    match drongo::api::serve(&server) {
        Ok(a) => println!("Management: http://{a}/rpc"),
        Err(e) => println!("Management: not listening ({e})"),
    }
    if std::io::stdin().is_terminal() {
        let mut term = Console::new(std::io::stdin().lock(), std::io::stdout());
        Session::new(server.clone(), &mut term, LOCAL.into(), false).run();
    }
    loop {
        std::thread::park();
    }
}
