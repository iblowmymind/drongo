//! `drongo-manager [--connect host:port --token drongo-…]`: open the
//! management console.  Servers added in it are remembered; `--connect`
//! adds one for this run.

// A program with windows of its own: Windows opens no console beside it.  A
// debug build keeps the console, for panics.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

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
            tell("usage: drongo-manager [--connect <host:port> --token <token>]");
            std::process::exit(2);
        }
    }
    if let Err(e) = ui::run(launch) {
        tell(&format!("drongo-manager: {e}"));
        std::process::exit(1);
    }
}

/// Say why the manager does not start: on standard error, and on Windows in
/// a message box too, since a program without a console has no terminal to
/// write to.
fn tell(message: &str) {
    eprintln!("{message}");
    #[cfg(all(windows, not(debug_assertions)))]
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Drongo Manager").set_description(message).show();
}
