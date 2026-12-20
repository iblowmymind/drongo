//! Traces, kept as SDS 14 keeps them (scsx StartTrace, StopTrace,
//! ListTraces, DeleteTrace): one control file per trace in the prefix's
//! `trace/` folder, named `NAME` while the trace is started and `_NAME`
//! while it is stopped.  The first line of a control file that is neither
//! empty nor a `#` comment says what the trace is.  A started trace's
//! program writes its lines to `NAME_<process number>`; Delete Trace
//! removes those files (`NAME_*`, `NAME.*`) and keeps the control file.
//!
//! A trace's name never holds an underscore: SDS tells started control
//! files from everything else by the lack of one.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Executive command lines, with who typed them.
pub const EXEC: &str = "EXEC";
/// Courier calls this server answers, with how each ended.
pub const COURIER: &str = "COURIER";

/// The traces a new prefix has, all stopped, with what each says it is.
const SHIPPED: [(&str, &str); 2] = [(COURIER, "Courier calls answered"), (EXEC, "Executive commands")];

/// The most control files listed, and the bytes of one read.
const MAX_TRACES: usize = 256;
const MAX_CONTROL: u64 = 4096;
/// A trace file is not written past this size.
const MAX_TRACE_FILE: u64 = 8 << 20;
/// How long a look at which traces are started is trusted.
const FRESH: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trace {
    pub name: String,
    pub started: bool,
    pub comment: Option<String>,
}

pub struct Traces {
    dir: PathBuf,
    started: Mutex<Option<(Instant, Vec<String>)>>,
}

impl Traces {
    /// The traces in `dir`, made with the shipped traces stopped where a
    /// trace of that name is not there yet.
    pub fn open(dir: &Path) -> io::Result<Traces> {
        std::fs::create_dir_all(dir)?;
        for (name, what) in SHIPPED {
            if !dir.join(name).exists() && !dir.join(format!("_{name}")).exists() {
                std::fs::write(dir.join(format!("_{name}")), format!("# Drongo trace control file: Start Trace starts it.\n{what}\n"))?;
            }
        }
        Ok(Traces { dir: dir.to_path_buf(), started: Mutex::new(None) })
    }

    /// Every trace, sorted by name, as List Traces shows them.
    pub fn list(&self) -> Vec<Trace> {
        let mut v: Vec<Trace> = Vec::new();
        let Ok(entries) = std::fs::read_dir(&self.dir) else { return v };
        for e in entries.flatten().take(MAX_TRACES * 4) {
            let Some(file) = e.file_name().to_str().map(str::to_string) else { continue };
            let (name, started) = match file.strip_prefix('_') {
                Some(n) if !n.is_empty() && !n.contains('_') => (n.to_string(), false),
                Some(_) => continue,
                None if file.contains('_') || file.contains('.') => continue,
                None => (file.clone(), true),
            };
            v.push(Trace { comment: comment(&e.path()), name, started });
            if v.len() == MAX_TRACES {
                break;
            }
        }
        v.sort_by(|a, b| a.name.cmp(&b.name).then(b.started.cmp(&a.started)));
        v
    }

    pub fn start(&self, name: &str) -> io::Result<()> {
        self.rename(&format!("_{name}"), name)
    }

    pub fn stop(&self, name: &str) -> io::Result<()> {
        self.rename(name, &format!("_{name}"))
    }

    fn rename(&self, from: &str, to: &str) -> io::Result<()> {
        *self.started.lock().unwrap_or_else(|p| p.into_inner()) = None;
        std::fs::rename(self.dir.join(from), self.dir.join(to))
    }

    /// Delete a trace's files (`NAME_*` and `NAME.*`); its control file
    /// stays.
    pub fn delete(&self, name: &str) -> io::Result<()> {
        for e in std::fs::read_dir(&self.dir)?.flatten() {
            let Some(file) = e.file_name().to_str().map(str::to_string) else { continue };
            if file.strip_prefix(name).is_some_and(|rest| rest.starts_with(['_', '.'])) {
                std::fs::remove_file(e.path())?;
            }
        }
        Ok(())
    }

    /// Whether the trace is started (looked at most once a second).
    pub fn on(&self, name: &str) -> bool {
        let mut st = self.started.lock().unwrap_or_else(|p| p.into_inner());
        if st.as_ref().is_none_or(|(at, _)| at.elapsed() > FRESH) {
            let names = self.list().into_iter().filter(|t| t.started).map(|t| t.name).collect();
            *st = Some((Instant::now(), names));
        }
        st.as_ref().is_some_and(|(_, names)| names.iter().any(|n| n == name))
    }

    /// Write a line to a started trace's file, with the time.
    pub fn write(&self, name: &str, line: &str) {
        if !self.on(name) {
            return;
        }
        let path = self.dir.join(format!("{name}_{}", std::process::id()));
        if std::fs::metadata(&path).is_ok_and(|m| m.len() >= MAX_TRACE_FILE) {
            return;
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(f, "{} {line}", crate::exec::format::local_date(crate::store::now_unix()));
        }
    }
}

/// A control file's first line that is neither empty nor a comment.
fn comment(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(MAX_CONTROL).read_to_string(&mut text).ok()?;
    text.lines().map(str::trim_end).find(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_string)
}

#[cfg(test)]
mod tests;
