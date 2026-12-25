//! Puts the files of the web apps (web/dist, made by scripts/build-web.sh)
//! in the program, compressed.  One that was not built has no files, and
//! its address says so.

use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// The code of an app's list of files.
fn app(name: &str, web: &Path, out: &Path, code: &mut String) {
    let root = web.join(name);
    let mut all = Vec::new();
    // The pages themselves are made of this library, which then serves
    // nothing.
    if std::env::var("CARGO_CFG_TARGET_FAMILY").as_deref() != Ok("wasm") {
        files(&root, &mut all);
    }
    all.sort();
    code.push_str(&format!("static {}: &[File] = &[\n", name.to_uppercase()));
    for (n, p) in all.iter().enumerate() {
        let path = p.strip_prefix(&root).unwrap_or(p).to_string_lossy().replace('\\', "/");
        let (kind, gzipped) = match p.extension().and_then(|e| e.to_str()) {
            Some("html") => ("text/html; charset=utf-8", true),
            Some("css") => ("text/css; charset=utf-8", true),
            Some("js") => ("text/javascript; charset=utf-8", true),
            Some("wasm") => ("application/wasm", true),
            Some("png") => ("image/png", false),
            _ => panic!("no type for {path}"),
        };
        let plain = std::fs::read(p).unwrap();
        let tag: String = Sha256::digest(&plain).iter().take(12).map(|b| format!("{b:02x}")).collect();
        let kept = out.join(format!("{name}-{n}"));
        let bytes = if gzipped {
            let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
            z.write_all(&plain).unwrap();
            z.finish().unwrap()
        } else {
            plain
        };
        std::fs::write(&kept, bytes).unwrap();
        code.push_str(&format!("    File {{ path: {path:?}, kind: {kind:?}, tag: \"\\\"{tag}\\\"\", gzipped: {gzipped}, bytes: include_bytes!({kept:?}) }},\n"));
    }
    code.push_str("];\n");
}

fn main() {
    let folder = |k| PathBuf::from(std::env::var(k).unwrap());
    let (web, out) = (folder("CARGO_MANIFEST_DIR").join("web/dist"), folder("OUT_DIR"));
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=web/dist");
    let mut code = String::new();
    app("manager", &web, &out, &mut code);
    app("client", &web, &out, &mut code);
    std::fs::write(out.join("pages.rs"), code).unwrap();
}
