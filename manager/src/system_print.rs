//! Printing a PDF on this computer: straight to the system's default
//! printer, or through the system's print dialog.
//!
//! - macOS: `lpr` prints; the Finder's `print` opens the PDF's own
//!   application (Preview) with its print dialog.
//! - Linux and the BSDs: `lp` (or `lpr`) prints; there is no system print
//!   dialog outside a toolkit, so the PDF opens in the default viewer
//!   (`xdg-open`), whose Print shows one.
//! - Windows: the PDF's application prints it (`Start-Process -Verb
//!   Print`); for the dialog it opens in that application.
//!
//! The file's path is passed as an argument or in the environment, never
//! inside a command line, so no name can run as a command.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where PDFs fetched for printing are kept: a folder of the system's
/// temporary folder.
pub fn folder() -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join("drongo-manager-print");
    std::fs::create_dir_all(&dir).map_err(|e| t!("print-system-no-folder", error = e.to_string()))?;
    Ok(dir)
}

/// The commands that print `path`, best first; `dialog` asks for the
/// system's print dialog.
pub fn commands(path: &Path, dialog: bool) -> Vec<Command> {
    let mut out = Vec::new();
    if cfg!(target_os = "macos") {
        if dialog {
            let mut c = Command::new("osascript");
            c.args(["-e", "on run argv", "-e", "tell application \"Finder\" to print (POSIX file (item 1 of argv))", "-e", "end run"]).arg(path);
            out.push(c);
        } else {
            let mut c = Command::new("lpr");
            c.arg(path);
            out.push(c);
        }
    } else if cfg!(windows) {
        let verb = if dialog { "Open" } else { "Print" };
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-NonInteractive", "-Command", &format!("Start-Process -FilePath $env:DRONGO_PRINT_FILE -Verb {verb}")]).env("DRONGO_PRINT_FILE", path);
        out.push(c);
    } else if dialog {
        let mut c = Command::new("xdg-open");
        c.arg(path);
        out.push(c);
    } else {
        for program in ["lp", "lpr"] {
            let mut c = Command::new(program);
            c.arg(path);
            out.push(c);
        }
    }
    out
}

/// Print `path` with the first command that starts; it runs on in the
/// background. Why not, when none starts.
pub fn print(path: &Path, dialog: bool) -> Result<(), String> {
    let mut last = String::new();
    for mut c in commands(path, dialog) {
        let program = c.get_program().to_string_lossy().into_owned();
        match c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            Ok(mut child) => {
                // Reap it when it ends, so it doesn't linger.
                std::thread::spawn(move || child.wait());
                return Ok(());
            }
            Err(e) => last = t!("print-system-cannot-run", program = program, error = e.to_string()),
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_is_an_argument_never_part_of_a_command_line() {
        let path = Path::new("/tmp/a\"; rm -rf ~; \".pdf");
        for dialog in [false, true] {
            let cs = commands(path, dialog);
            assert!(!cs.is_empty());
            for c in cs {
                let in_args = c.get_args().any(|a| a == path.as_os_str());
                let in_env = c.get_envs().any(|(_, v)| v == Some(path.as_os_str()));
                assert!(in_args || in_env, "{c:?}");
                assert!(c.get_args().filter(|a| *a != path.as_os_str()).all(|a| !a.to_string_lossy().contains("rm -rf")), "{c:?}");
            }
        }
    }
}
