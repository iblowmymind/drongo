//! The web apps' files, as scripts/build-web.sh made them, built into the
//! program (build.rs).

use super::http::{Answer, Head, Status};

/// One file of a page.
struct File {
    path: &'static str,
    kind: &'static str,
    /// Changes whenever the file does.
    tag: &'static str,
    gzipped: bool,
    bytes: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/pages.rs"));

/// What a page may load and do: only what is from this server, and the
/// files it makes itself.
const POLICY: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' blob:; connect-src 'self' blob:; frame-src blob:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// Answer a GET for one of the Manager's files.
pub fn manager(head: &Head) -> Answer {
    file(MANAGER, "Manager", head)
}

/// Answer a GET for one of the client's files.
pub fn client(head: &Head) -> Answer {
    file(CLIENT, "Client", head)
}

fn file(app: &[File], name: &str, head: &Head) -> Answer {
    let path = head.path.split('?').next().unwrap_or_default();
    let path = if path == "/" { "index.html" } else { path.trim_start_matches('/') };
    let Some(f) = app.iter().find(|f| f.path == path) else {
        let why = if app.is_empty() { format!("This Drongo was built without the web {name} (scripts/build-web.sh).") } else { "Not found.".into() };
        return Answer::new(Status::NOT_FOUND, "text/plain; charset=utf-8", why.into_bytes());
    };
    let answer = if head.header("if-none-match") == Some(f.tag) { Answer::empty(Status::NOT_MODIFIED) } else { Answer::new(Status::OK, f.kind, f.bytes) };
    let answer = answer.with("ETag", f.tag).with("Cache-Control", "no-cache").with("Content-Security-Policy", POLICY).with("Referrer-Policy", "no-referrer");
    if f.gzipped { answer.with("Content-Encoding", "gzip") } else { answer }
}
