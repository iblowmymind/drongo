//! Printing a PDF on this computer: straight to the system's default
//! printer, or through the system's print dialog.
//!
//! - macOS: `lpr` prints. The dialog is AppKit's own print panel, shown
//!   by a small JavaScript for Automation script through PDFKit (no other
//!   application is asked, so no automation permission is needed); if it
//!   can't run, the PDF opens in Preview, whose File › Print shows it.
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

/// AppKit's print panel for the PDF named by the first argument, through
/// PDFKit: scaled to fit the paper, turned to match. It ends with an
/// error (and so a non-zero status) when the PDF can't be read.
const MAC_PRINT_PANEL: &str = r#"ObjC.import('Cocoa'); ObjC.import('Quartz');
function run(argv) {
    var app = $.NSApplication.sharedApplication;
    app.setActivationPolicy($.NSApplicationActivationPolicyAccessory);
    app.activateIgnoringOtherApps(true);
    var doc = $.PDFDocument.alloc.initWithURL($.NSURL.fileURLWithPath(argv[0]));
    if (doc.isNil()) { throw new Error('cannot read ' + argv[0]); }
    var op = doc.printOperationForPrintInfoScalingModeAutoRotate($.NSPrintInfo.sharedPrintInfo, 1, true);
    if (op.isNil()) { throw new Error('cannot print ' + argv[0]); }
    op.setShowsPrintPanel(true);
    op.setShowsProgressPanel(true);
    op.runOperation;
}"#;

/// Windows' process creation flag for a console program without a window.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The commands that print `path`, best first; `dialog` asks for the
/// system's print dialog.
pub fn commands(path: &Path, dialog: bool) -> Vec<Command> {
    let mut out = Vec::new();
    if cfg!(target_os = "macos") {
        if dialog {
            let mut c = Command::new("osascript");
            c.args(["-l", "JavaScript", "-e", MAC_PRINT_PANEL]).arg(path);
            out.push(c);
            // When the panel can't be shown: Preview, and its File › Print.
            let mut c = Command::new("open");
            c.args(["-a", "Preview"]).arg(path);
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
        // The manager has no console to share, so PowerShell would open one.
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, CREATE_NO_WINDOW);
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

/// Print `path` with the first command that runs; it goes on in the
/// background, and if it ends in failure the next command is tried (on
/// macOS, Preview for the dialog). Why not, when none starts.
pub fn print(path: &Path, dialog: bool) -> Result<(), String> {
    let mut commands = commands(path, dialog).into_iter();
    let mut last = String::new();
    while let Some(mut c) = commands.next() {
        let program = c.get_program().to_string_lossy().into_owned();
        match c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            Ok(mut child) => {
                let rest: Vec<Command> = commands.collect();
                std::thread::spawn(move || {
                    if child.wait().is_ok_and(|s| s.success()) {
                        return;
                    }
                    for mut c in rest {
                        if c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) {
                            return;
                        }
                    }
                });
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
