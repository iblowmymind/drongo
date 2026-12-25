//! What the manager remembers between runs: the servers it manages and
//! its preferences.  No password and no session is ever among them.

use serde::{Deserialize, Serialize};
use crate::host;
use crate::model::FileFormat;
use std::io;
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedServer {
    /// What the manager calls it.
    pub label: String,
    /// `host:port` of its Management Address.
    pub address: String,
    /// Who last logged on, for the log on's Name field.
    #[serde(default)]
    pub user: String,
    /// Its name in the Clearinghouse, once it has answered.
    #[serde(default)]
    pub name: String,
}

/// A Clearinghouse search kept under a name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Search {
    pub name: String,
    pub text: String,
    /// The tab it is on.
    #[serde(rename = "kind")]
    pub tab: Tab,
    /// Where it looks; both empty is everywhere.
    pub organization: String,
    pub domain: String,
}

/// The tabs of the Clearinghouse's objects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tab {
    #[serde(rename = "User")]
    Users,
    #[serde(rename = "Group")]
    Groups,
    #[serde(rename = "Workstation")]
    Workstations,
    #[serde(rename = "Server")]
    Servers,
    #[serde(rename = "File Service")]
    Volumes,
    #[serde(rename = "Print Service")]
    Printers,
    #[serde(rename = "Authentication Service")]
    Services,
    #[serde(rename = "RS232C Port")]
    Connections,
    /// Also for a kind with no tab of its own.
    #[default]
    #[serde(rename = "", other)]
    All,
}

/// What the manager does with each document a printer prints: nothing
/// (it waits in the printer's History), print it on this computer's
/// default printer, or open the system's print dialog for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrinterAction {
    #[default]
    None,
    Print,
    Dialog,
}

impl PrinterAction {
    pub const ALL: [PrinterAction; 3] = [PrinterAction::Print, PrinterAction::Dialog, PrinterAction::None];
}

/// Follow the system's theme, or hold one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub servers: Vec<SavedServer>,
    /// Seconds between polls.
    pub interval: u64,
    pub appearance: Appearance,
    pub rules: crate::alarms::Rules,
    /// The language shown (a bundled locale, `tr-TR`); None follows the
    /// system's.
    pub language: Option<String>,
    /// Each printer's default action, by server and printer name; a
    /// printer not here does nothing.
    pub printer_actions: std::collections::BTreeMap<String, std::collections::BTreeMap<String, PrinterAction>>,
    /// Each table's column widths as last dragged, by the table's id,
    /// every column's.
    pub column_widths: std::collections::BTreeMap<String, Vec<f32>>,
    /// The Clearinghouse searches kept.
    pub searches: Vec<Search>,
    /// How files leave a volume for this computer.
    pub save_as: FileFormat,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { servers: Vec::new(), interval: 5, appearance: Appearance::System, rules: crate::alarms::Rules::default(), language: None, printer_actions: std::collections::BTreeMap::new(), column_widths: std::collections::BTreeMap::new(), searches: Vec::new(), save_as: FileFormat::default() }
    }
}

/// Read settings (`host::settings_path`); none kept is the defaults,
/// broken ones an error.
pub fn load(path: &Path) -> Result<Settings, String> {
    let told = |e: String| format!("{}: {e}", path.display());
    match host::kept(path).map_err(|e| told(e.to_string()))? {
        Some(text) => serde_json::from_slice(&text).map_err(|e| told(e.to_string())),
        None => Ok(Settings::default()),
    }
}

pub fn save(path: &Path, s: &Settings) -> io::Result<()> {
    host::keep(path, &serde_json::to_vec_pretty(s).map_err(io::Error::other)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_a_missing_file_is_the_defaults() {
        let dir = std::env::temp_dir().join(format!("drongo-manager-test-{}", std::process::id()));
        let p = dir.join("settings.json");
        let _ = std::fs::remove_file(&p);
        assert_eq!(load(&p), Ok(Settings::default()));
        let s = Settings { servers: vec![SavedServer { label: "A".into(), address: "localhost:3335".into(), user: "Alice Ames".into(), name: "A:D:O".into() }], interval: 9, ..Settings::default() };
        save(&p, &s).unwrap();
        assert_eq!(load(&p), Ok(s));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_broken_settings_file_is_reported_not_replaced() {
        let dir = std::env::temp_dir().join(format!("drongo-manager-broken-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("settings.json");
        std::fs::write(&p, b"{not json").unwrap();
        assert!(load(&p).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
