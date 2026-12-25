//! `drongo-client [host:port]`: a person's files, documents, mail and
//! printing on a Drongo server.  Built for a browser, it is a page of the
//! server's own.

// A program with windows of its own: Windows opens no console beside it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use drongo_client::app::{App, Launch};
use drongo_client::http::Http;
use drongo_manager::host;

#[cfg(target_family = "wasm")]
fn main() {
    host::open(|ctx| {
        let mut app = App::new(ctx, Launch { connect: Box::new(|ctx, to| Box::new(Http::new(ctx, to))), address: host::address(), server: drongo_client::app::Server::Fixed });
        move |root| app.show(root)
    });
}

#[cfg(not(target_family = "wasm"))]
fn main() {
    use drongo_client::app::{self, Server};
    let args: Vec<String> = std::env::args().skip(1).collect();
    let kept = host::settings_path().map(|p| p.with_file_name("client-server"));
    let address = match args.as_slice() {
        [] => kept.as_deref().and_then(app::kept_address).unwrap_or_default(),
        [address] if !address.starts_with('-') => address.clone(),
        _ => {
            eprintln!("usage: drongo-client [<host:port>]");
            std::process::exit(2);
        }
    };
    let launch = Launch { connect: Box::new(|ctx, to| Box::new(Http::new(ctx, to))), address, server: Server::Asked { kept } };
    let options = eframe::NativeOptions { viewport: app::viewport(), ..Default::default() };
    if let Err(e) = eframe::run_native(&app::title(), options, Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, launch))))) {
        eprintln!("drongo-client: {e}");
        std::process::exit(1);
    }
}
