//! `drongo-manager [--connect host:port]`: open the management console.
//! Servers added in it are remembered; `--connect` adds one for this run.
//! Built for a browser, it is the console in a page of a Drongo server's.

// A program with windows of its own: Windows opens no console beside it.  A
// debug build keeps the console, for panics.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(target_family = "wasm")]
fn main() {
    use drongo_manager::client::Endpoint;
    use drongo_manager::{host, ui};
    host::open(|ctx| {
        let here = host::address();
        let mut app = ui::App::new(ctx, ui::Launch { connect: Some((here.clone(), Endpoint::new(here))), settings: host::settings_path() });
        move |root| app.show(root)
    });
}

#[cfg(not(target_family = "wasm"))]
fn main() {
    use drongo_manager::client::Endpoint;
    use drongo_manager::ui::{self, Launch};
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut launch = Launch { settings: drongo_manager::host::settings_path(), ..Launch::default() };
    match args.as_slice() {
        [] => {}
        [c, address] if c == "--connect" => launch.connect = Some((address.clone(), Endpoint::new(address))),
        _ => {
            tell("usage: drongo-manager [--connect <host:port>]");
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
#[cfg(not(target_family = "wasm"))]
fn tell(message: &str) {
    eprintln!("{message}");
    #[cfg(all(windows, not(debug_assertions)))]
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Drongo Manager").set_description(message).show();
}
