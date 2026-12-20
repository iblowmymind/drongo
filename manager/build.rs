//! Bundles the Fluent files: every `locales/<locale>/*.ftl` is compiled
//! into the manager, so a new language is a new folder and nothing else.

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    // Read when the script runs, not when it is built: a build script
    // compiled for another checkout must bundle this one's files.
    let Some(manifest) = std::env::var_os("CARGO_MANIFEST_DIR") else { return };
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
