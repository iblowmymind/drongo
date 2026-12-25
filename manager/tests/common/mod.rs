//! A real Drongo server in this process, for the tests that talk to one:
//! the integration tests here, and unit tests by path.

use drongo::api::tokens::{self, Scope};
use drongo::prefix::Prefix;
use drongo::server::Server;
use std::sync::Arc;

/// A fresh server on loopback ports of its own, its address and a token of
/// `scope`.
pub fn server(tag: &str, scope: Scope) -> (Arc<Server>, String, String) {
    let d = std::env::temp_dir().join(format!("drongo-manager-live-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = Prefix::open(&d).unwrap();
    // A prefix already through genesis (its name is what marks that).
    p.set(drongo::prefix::profile::SERVER, "Network Number", "1").unwrap();
    p.set(drongo::prefix::profile::SERVER, "Server Name", "Drongo:Drongo:Xerox").unwrap();
    p.set("Network", "NetHub Address", "127.0.0.1:0").unwrap();
    p.set(drongo::prefix::profile::SERVER, "Management Address", "127.0.0.1:0").unwrap();
    p.set(drongo::prefix::profile::SERVER, "Executive Address", "127.0.0.1:0").unwrap();
    // Set up as an administrator would: a new prefix has no volume or
    // printer and runs no service.
    let volumes = drongo::volumes::Volumes::open(&p.path("fs")).unwrap();
    volumes.create("Drongo:Drongo:Xerox").unwrap();
    volumes.set_state("Drongo:Drongo:Xerox", drongo::volumes::State::Online).unwrap();
    drongo::print::spooler::Spooler::open(&p.path("print"), p.sealer.clone()).unwrap().add_printer("Drongo:Drongo:Xerox").unwrap();
    for svc in drongo::catalog::Service::ALL {
        p.set_active(svc, true).unwrap();
    }
    let secret = tokens::create(&p.config, "manager", scope).unwrap();
    let s = Server::start(p).unwrap();
    let addr = drongo::api::serve(&s).unwrap();
    (s, addr.to_string(), secret)
}
