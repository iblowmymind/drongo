//! Bundles the client's Fluent files.  On Windows the program also gets
//! its icon.

#[path = "../manager/icon.rs"]
mod icon;
#[path = "../manager/locales.rs"]
mod locales;

fn main() {
    // Read when the script runs, as the manager's does.
    let Some(manifest) = std::env::var_os("CARGO_MANIFEST_DIR") else { return };
    let manifest = std::path::Path::new(&manifest);
    icon::link(manifest, "client.res");
    locales::bundle(manifest);
}
