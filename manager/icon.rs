//! The Windows programs' icons (scripts/make-icons.sh), for the build
//! scripts of the manager and the client.

use std::path::Path;

/// Link the icon `packaging/<file>` into the package's programs alone: a
/// program that has the package as a library has its own.
pub fn link(manifest: &Path, file: &str) {
    let resource = manifest.join("..").join("packaging").join(file);
    println!("cargo:rerun-if-changed={}", resource.display());
    // Microsoft's linker takes a compiled resource as it is.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins={}", resource.display());
    }
}
