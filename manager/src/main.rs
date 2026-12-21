//! `drongo-manager [--connect host:port --token drongo-…]`: open the
//! management console.  Servers added in it are remembered; `--connect`
//! adds one for this run.

use drongo_manager::saved::SavedServer;
use drongo_manager::ui::{self, Launch};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut launch = Launch { settings: drongo_manager::saved::path(), ..Launch::default() };
    match args.as_slice() {
        [] => {}
        [c, address, t, token] if c == "--connect" && t == "--token" => {
            launch.connect = Some(SavedServer { label: address.clone(), address: address.clone(), token: token.clone(), name: String::new() });
        }
        _ => {
            eprintln!("usage: drongo-manager [--connect <host:port> --token <token>]");
            std::process::exit(2);
        }
    }
    if let Err(e) = ui::run(launch) {
        eprintln!("drongo-manager: {e}");
        std::process::exit(1);
    }
}
