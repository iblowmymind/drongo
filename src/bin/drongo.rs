//! `drongo <prefix>`: run a Drongo server on a prefix folder, initializing
//! it if it is empty.  The server attaches to its Ethernet as the profile
//! says (by default it hosts a NetHub at localhost:3333), runs its active
//! services, and takes remote Executives at the profile's Executive
//! Address.  On a terminal, the server's own Executive runs on it.

use drongo::exec::{term::Console, Session};
use drongo::prefix::Prefix;
use drongo::server::{Server, LOCAL};
use std::io::IsTerminal;
use std::path::PathBuf;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let (Some(root), None) = (args.next(), args.next()) else {
        eprintln!("usage: drongo <prefix>");
        std::process::exit(2);
    };
    let root = PathBuf::from(root);
    let prefix = match Prefix::open(&root) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("drongo: {}: {e}", root.display());
            std::process::exit(1);
        }
    };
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
    if std::io::stdin().is_terminal() {
        let mut term = Console::new(std::io::stdin().lock(), std::io::stdout());
        Session::new(server.clone(), &mut term, LOCAL.into(), false).run();
    }
    loop {
        std::thread::park();
    }
}
