//! Bundles the Fluent files: every `locales/<locale>/*.ftl` is compiled
//! into the manager, so a new language is a new folder and nothing else.
//! On Windows the program also gets its icon.

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    // Read when the script runs, not when it is built: a build script
    // compiled for another checkout must bundle this one's files.
    let Some(manifest) = std::env::var_os("CARGO_MANIFEST_DIR") else { return };
    version(Path::new(&manifest));
    icon(Path::new(&manifest));
    let root = Path::new(&manifest).join("locales");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut locales: Vec<(String, Vec<std::path::PathBuf>)> = Vec::new();
    if let Ok(dirs) = std::fs::read_dir(&root) {
        for d in dirs.flatten() {
            let path = d.path();
            if !path.is_dir() {
                continue;
            }
            println!("cargo:rerun-if-changed={}", path.display());
            let mut files: Vec<_> = std::fs::read_dir(&path).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "ftl")).collect();
            files.sort();
            for f in &files {
                println!("cargo:rerun-if-changed={}", f.display());
            }
            locales.push((d.file_name().to_string_lossy().into_owned(), files));
        }
    }
    locales.sort();
    let mut out = String::from("/// Every bundled locale: its name and its files (name, text).\npub const LOCALES: &[(&str, &[(&str, &str)])] = &[\n");
    for (name, files) in &locales {
        let _ = writeln!(out, "    ({name:?}, &[");
        for f in files {
            let file = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let _ = writeln!(out, "        ({file:?}, include_str!({:?})),", f.display().to_string());
        }
        out.push_str("    ]),\n");
    }
    out.push_str("];\n");
    let Some(dir) = std::env::var_os("OUT_DIR") else { return };
    if let Err(e) = std::fs::write(Path::new(&dir).join("locales.rs"), out) {
        println!("cargo:warning=cannot write the locale table: {e}");
    }
}

/// The Windows program's icon (scripts/make-icons.sh), linked into the
/// manager alone: a program that embeds it has its own.
fn icon(manifest: &Path) {
    let resource = manifest.join("..").join("packaging").join("icon.res");
    println!("cargo:rerun-if-changed={}", resource.display());
    // Microsoft's linker takes a compiled resource as it is.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins={}", resource.display());
    }
}

/// The manager's version, as `DRONGO_VERSION`: Drongo's, from the
/// `[package]` of ../Cargo.toml, or `DRONGO_BUILD_VERSION` where a release
/// build names its own (`nightly.<commit>`).
fn version(manifest: &Path) {
    println!("cargo:rerun-if-env-changed=DRONGO_BUILD_VERSION");
    let drongo = manifest.join("..").join("Cargo.toml");
    println!("cargo:rerun-if-changed={}", drongo.display());
    let named = std::env::var("DRONGO_BUILD_VERSION").ok().filter(|v| !v.trim().is_empty());
    let version = match named {
        Some(v) => v.trim().to_owned(),
        None => match std::fs::read_to_string(&drongo).ok().as_deref().and_then(package_version) {
            Some(v) => v,
            None => {
                println!("cargo:warning=no [package] version in {}", drongo.display());
                "unknown".to_owned()
            }
        },
    };
    println!("cargo:rustc-env=DRONGO_VERSION={version}");
}

/// `version = "X"` in the `[package]` table of a Cargo.toml.
fn package_version(toml: &str) -> Option<String> {
    let mut in_package = false;
    for line in toml.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package {
            let Some((key, value)) = line.split_once('=') else { continue };
            if key.trim() == "version" {
                return value.trim().strip_prefix('"')?.split('"').next().map(str::to_owned);
            }
        }
    }
    None
}
