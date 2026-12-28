//! The Screen Fonts tab: the families installed, the hyphenation
//! dictionaries, the files of icons, and what documents asked for in vain.

use super::super::super::grid::{Col, Grid};
use super::super::super::kit::{self, Fetch, Here, Sort, SortKey};
use super::super::super::{frame, style, widgets};
use crate::host::{self, Pick, Picking};
use eframe::egui::{self, Color32};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// An installed file: a font, a dictionary for a language, or icons.
#[derive(Clone, Debug, Deserialize)]
struct File {
    name: String,
    #[serde(default)]
    families: Vec<String>,
    /// The characters its fonts are for. An older server does not say.
    #[serde(default)]
    script: String,
    #[serde(default)]
    sizes: Vec<u16>,
    #[serde(default)]
    styles: Vec<String>,
    language: Option<String>,
    /// How many it has.
    icons: Option<usize>,
    bytes: u64,
    added: i64,
}

#[derive(Clone, Debug, Deserialize)]
struct Missing {
    family: String,
    size: u16,
}

/// `webClient.fonts`.
#[derive(Clone, Debug, Default, Deserialize)]
struct Installed {
    installed: Vec<File>,
    missing: Vec<Missing>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    #[default]
    Family,
    Dictionary,
    Icons,
}

/// A family in one language, of all the files that have it, or all the icons.
#[derive(Clone, Debug, Default, PartialEq)]
struct Row {
    name: String,
    /// The files to delete with it; none if the family is not installed.
    files: Vec<String>,
    sizes: BTreeSet<u16>,
    styles: Vec<String>,
    kind: Kind,
    icons: usize,
    /// The sizes asked for that are not here.
    missing: BTreeSet<u16>,
    bytes: u64,
    added: i64,
}

/// A family as Xerox named its fonts for other languages: Japanese Classic.
/// They have the kana and the kanji in files of their own.
fn named(family: &str, script: &str) -> String {
    match script {
        "Arabic" => t!("web-service-arabic", family = family),
        "Hebrew" => t!("web-service-hebrew", family = family),
        "Chinese" => t!("web-service-chinese", family = family),
        "Kana" | "Kanji" => t!("web-service-japanese", family = family),
        _ => family.to_string(),
    }
}

fn rows(all: &Installed) -> Vec<Row> {
    let mut rows: BTreeMap<(String, Kind), Row> = BTreeMap::new();
    for f in &all.installed {
        let (name, kind) = match (&f.language, f.icons) {
            (Some(l), _) => (l.clone(), Kind::Dictionary),
            (None, Some(_)) => (t!("web-service-icons-row"), Kind::Icons),
            (None, None) => (named(&f.families.join(", "), &f.script), Kind::Family),
        };
        let row = rows.entry((name.clone(), kind)).or_insert_with(|| Row { name, kind, ..Row::default() });
        row.files.push(f.name.clone());
        row.sizes.extend(&f.sizes);
        for s in &f.styles {
            if !row.styles.contains(s) {
                row.styles.push(s.clone());
            }
        }
        row.icons += f.icons.unwrap_or(0);
        row.bytes += f.bytes;
        row.added = row.added.max(f.added);
    }
    for m in &all.missing {
        rows.entry((m.family.clone(), Kind::Family)).or_insert_with(|| Row { name: m.family.clone(), ..Row::default() }).missing.insert(m.size);
    }
    rows.into_values().collect()
}

fn listed(sizes: &BTreeSet<u16>) -> String {
    sizes.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
}

/// What installing a file answers.
#[derive(Default, Deserialize)]
struct Added {
    fonts: usize,
    dictionaries: usize,
    icons: usize,
    known: usize,
}

#[derive(Default)]
pub(super) struct Fonts {
    list: Fetch<Installed>,
    filter: String,
    selected: Option<(String, Kind)>,
    sort: Sort,
    picking: Option<(Pick, Picking)>,
    adding: kit::Batch,
}

impl Fonts {
    pub fn expire(&mut self) {
        self.list.expire();
    }

    fn chosen(&self) -> Option<Row> {
        let all = rows(self.list.ok()?);
        all.into_iter().find(|r| self.selected.as_ref().is_some_and(|(n, k)| *n == r.name && *k == r.kind) && !r.files.is_empty())
    }

    /// Right to left.
    pub fn buttons(&mut self, ui: &mut egui::Ui, here: &mut Here) {
        kit::filter(ui, &mut self.filter, &t!("web-service-filter"), 200.);
        let files = here.button_when(ui, !self.adding.running(), "webClient.font.add", &t!("web-service-add-files"));
        let folder = here.button_when(ui, !self.adding.running(), "webClient.font.add", &t!("web-service-add-folder"));
        let chosen = self.chosen();
        if here.button_when(ui, chosen.is_some(), "webClient.font.delete", &t!("web-service-delete-font-ask")) {
            if let Some(r) = chosen {
                let calls = r.files.iter().map(|f| ("webClient.font.delete", json!({ "name": f }))).collect();
                here.confirm(&t!("web-service-delete-font-title"), if let Kind::Icons = r.kind { t!("web-service-delete-icons-text") } else { t!("web-service-delete-font-text", name = &r.name) }, &t!("web-service-delete-font-button"), true, t!("web-service-deleted-font", name = &r.name), calls);
            }
        }
        if files {
            self.picking = Some((Pick::Files, host::pick(&t!("web-service-add-files-title"), Pick::Files)));
        } else if folder {
            self.picking = Some((Pick::Folders, host::pick(&t!("web-service-add-folder-title"), Pick::Folders)));
        }
        let Some((what, picked)) = self.picking.as_mut().and_then(|(what, p)| Some((*what, p.take()?))) else { return };
        self.picking = None;
        let files = match what {
            Pick::File | Pick::Files => picked,
            Pick::Folders => kit::files_under(picked),
        };
        if !files.is_empty() {
            let jobs = files.into_iter().map(|f| kit::Job { label: kit::file_name(&f), method: "webClient.font.add", params: json!({}), file: Some(f), parts: true }).collect();
            self.adding = kit::Batch::new(&t!("web-service-adding"), jobs);
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, here: &mut Here) {
        if self.adding.pump(here.conn) {
            self.list.expire();
        }
        self.list.keep_fresh(here.conn, "webClient.fonts", json!({}), Duration::from_secs(10));
        if self.adding.running() || self.adding.finished() {
            let sum = self.adding.answers().iter().filter_map(|(_, v): &(kit::Job, Value)| serde_json::from_value::<Added>(v.clone()).ok()).fold(Added::default(), |a, b| Added { fonts: a.fonts + b.fonts, dictionaries: a.dictionaries + b.dictionaries, icons: a.icons + b.icons, known: a.known + b.known });
            let words = t!("web-service-added", fonts = sum.fonts, dictionaries = sum.dictionaries, icons = sum.icons, known = sum.known);
            if frame::padded(ui, |ui| self.adding.show(ui, &words)) {
                self.adding = kit::Batch::default();
            }
        }
        let Some(all) = self.list.show(ui).map(rows) else { return };
        let mut shown: Vec<&Row> = all.iter().filter(|r| kit::matches(&self.filter, &r.name)).collect();
        self.sort.apply(&mut shown, |r, c| match c {
            0 => kit::text_key(&r.name),
            1 => SortKey::Number(r.sizes.len() as f64),
            2 => SortKey::Number(r.styles.len() as f64),
            3 => SortKey::Number(r.bytes as f64),
            _ => SortKey::Number(r.added as f64),
        });
        // What is missing is why most come here.
        shown.sort_by_key(|r| r.missing.is_empty());
        let selected = shown.iter().position(|r| self.selected.as_ref().is_some_and(|(n, k)| *n == r.name && *k == r.kind));
        let columns = [
            Col::rest(t!("web-service-col-font")),
            Col::new(t!("web-service-col-sizes"), 280.),
            Col::new(t!("web-service-col-styles"), 230.),
            Col::new(t!("web-service-col-size"), 90.).right(),
            Col::new(t!("web-service-col-added"), 90.).right(),
        ];
        let red = |ui: &egui::Ui| if ui.visuals().dark_mode { style::error(ui.visuals()) } else { style::DESTRUCTIVE };
        let clicked = Grid::new("web-service-fonts", &columns).sort(&mut self.sort).selected(selected).show(ui, shown.len(), |n, c, ui| {
            let Some(r) = shown.get(n) else { return };
            let quiet: Color32 = style::secondary(ui.visuals());
            match c {
                0 if r.files.is_empty() => drop(ui.colored_label(red(ui), &r.name)),
                0 => drop(ui.label(widgets::strong(ui, &r.name)).on_hover_text(r.files.join("\n"))),
                1 if !r.missing.is_empty() => drop(ui.colored_label(red(ui), t!("web-service-missing", sizes = listed(&r.missing))).on_hover_text(listed(&r.sizes))),
                1 => drop(ui.colored_label(quiet, listed(&r.sizes))),
                2 => drop(ui.colored_label(quiet, match r.kind {
                    Kind::Family => r.styles.join(", "),
                    Kind::Dictionary => t!("web-service-hyphenation"),
                    Kind::Icons => t!("web-service-icon-count", count = r.icons),
                })),
                _ if r.files.is_empty() => {}
                3 => drop(ui.label(kit::bytes(r.bytes as f64))),
                _ => drop(ui.label(kit::when(r.added)).on_hover_text(kit::stamp(r.added))),
            }
        });
        if all.is_empty() {
            frame::padded(ui, |ui| kit::nothing(ui, &t!("web-service-no-fonts")));
        }
        if let Some(r) = clicked.row.and_then(|n| shown.get(n)) {
            self.selected = Some((r.name.clone(), r.kind));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_of_a_family_are_one_row_that_says_which_sizes_are_missing() {
        let font = |name: &str, family: &str, size: u16, style: &str| json!({"name": name, "families": [family], "sizes": [size], "styles": [style], "bytes": 100, "added": size});
        let all: Installed = serde_json::from_value(json!({
            "installed": [font("Classic 12", "Classic", 12, "Regular"), font("Classic 10", "Classic", 10, "Bold"), {"name": "English", "language": "English", "bytes": 5, "added": 1}, {"name": "Icons", "icons": 212, "bytes": 5, "added": 1}, {"name": "Icons (2)", "icons": 14, "bytes": 5, "added": 1}],
            "missing": [{"family": "Bodoni", "size": 12, "style": "Bold"}, {"family": "Classic", "size": 18, "style": "Regular"}],
        }))
        .unwrap();
        let rows = rows(&all);
        assert_eq!(rows.iter().map(|r| (r.name.as_str(), listed(&r.sizes), listed(&r.missing), r.files.len())).collect::<Vec<_>>(), [
            ("Bodoni", String::new(), "12".into(), 0),
            ("Classic", "10, 12".into(), "18".into(), 2),
            ("English", String::new(), String::new(), 1),
            ("Icons", String::new(), String::new(), 2),
        ]);
        assert_eq!((rows[1].bytes, rows[1].added, rows[2].kind, rows[3].kind, rows[3].icons), (200, 12, Kind::Dictionary, Kind::Icons, 226));
    }

    #[test]
    fn a_family_has_a_row_for_each_language_with_the_files_of_that_language() {
        let font = |name: &str, script: &str, sizes: &[u16]| json!({"name": name, "families": ["Classic"], "script": script, "sizes": sizes, "styles": ["Regular"], "bytes": 100, "added": 1});
        let all: Installed = serde_json::from_value(json!({
            "installed": [font("Classic 12", "Latin", &[12]), font("Classic Arabic", "Arabic", &[8]), font("Classic Chinese", "Chinese", &[24]), font("Classic Hebrew", "Hebrew", &[10]), font("Classic Kana", "Kana", &[8, 12]), font("Classic Kanji", "Kanji", &[8, 14])],
            "missing": [],
        }))
        .unwrap();
        let rows = rows(&all);
        assert_eq!(rows.iter().map(|r| (r.name.as_str(), listed(&r.sizes), r.files.join(", "))).collect::<Vec<_>>(), [
            ("Arabic Classic", "8".into(), "Classic Arabic".into()),
            ("Chinese Classic", "24".into(), "Classic Chinese".into()),
            ("Classic", "12".into(), "Classic 12".into()),
            ("Hebrew Classic", "10".into(), "Classic Hebrew".into()),
            ("Japanese Classic", "8, 12, 14".into(), "Classic Kana, Classic Kanji".into()),
        ]);
    }
}
