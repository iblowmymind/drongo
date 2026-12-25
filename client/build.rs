//! Bundles the client's Fluent files.

#[path = "../manager/locales.rs"]
mod locales;

fn main() {
    // Read when the script runs, as the manager's does.
    let Some(manifest) = std::env::var_os("CARGO_MANIFEST_DIR") else { return };
    locales::bundle(std::path::Path::new(&manifest));
}
