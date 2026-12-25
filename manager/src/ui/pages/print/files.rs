//! A printer's files tab: the folders whose files a document can take in,
//! its fonts, break pages and test patterns.

use super::super::super::grid::{Col, Grid};
use super::super::super::kit::{self, Fetch, Here, Sort};
use super::super::super::{frame, style, widgets};
use super::Dialog;
use crate::fleet::Allowed;
use crate::host::{self, Pick, Picking};
use crate::model::{PrintFile, Printer};
use eframe::egui;
use serde_json::json;
use std::time::Duration;

/// A printer's folders, by the names documents use, with their labels.
const FOLDERS: [(&str, &str); 10] = [
    ("FNT", t_id!("print-folder-fnt")),
    ("BP", t_id!("print-folder-bp")),
    ("FRM", t_id!("print-folder-frm")),
    ("IMG", t_id!("print-folder-img")),
    ("LGO", t_id!("print-folder-lgo")),
    ("LIB", t_id!("print-folder-lib")),
    ("SEQ", t_id!("print-folder-seq")),
    ("SPL", t_id!("print-folder-spl")),
    ("TP", t_id!("print-folder-tp")),
    ("XCS", t_id!("print-folder-xcs")),
];

pub(super) struct Files {
    folder: String,
    filter: String,
    list: Fetch<Vec<PrintFile>>,
    selected: Option<String>,
    sort: Sort,
    picking: Option<(Pick, Picking)>,
    adding: kit::Batch,
}

impl Default for Files {
    fn default() -> Files {
        Files { folder: "FNT".into(), filter: String::new(), list: Fetch::default(), selected: None, sort: Sort::default(), picking: None, adding: kit::Batch::default() }
    }
}

impl Files {
    /// Read the folder shown of another printer.
    pub fn forget(&mut self) {
        self.list = Fetch::default();
        self.selected = None;
    }

    /// The folder and name of the file chosen.
    pub fn chosen(&self) -> Option<(&str, &str)> {
        Some((&self.folder, self.selected.as_deref()?))
    }

    /// Add and delete files, right to left.
    pub fn buttons(&mut self, ui: &mut egui::Ui, here: &mut Here, p: &Printer, dialog: &mut Dialog) {
        let chosen = self.selected.clone();
        let delete = here.button_when(ui, chosen.is_some(), "print.file.delete", &t!("print-delete-file-ask"));
        if let Some(name) = chosen.as_ref().filter(|_| delete) {
            let params = json!({"printer": p.name, "folder": self.folder, "name": name});
            here.confirm(&t!("print-delete-file-title"), t!("print-delete-file-text", name = name, printer = p.name), &t!("print-delete-printer-button"), true, t!("print-deleted-file", name = name), vec![("print.file.delete", params)]);
            self.selected = None;
            self.list.expire();
        }
        if self.folder == "TP" && here.button_when(ui, chosen.is_some(), "print.testPattern", &t!("print-test-pattern-ask")) {
            if let Some(name) = chosen {
                *dialog = Dialog::TestPattern { printer: p.name.clone(), name, copies: String::new() };
            }
        }
        let folder = here.button(ui, "print.file.add", &t!("print-add-folder"));
        let files = here.button(ui, "print.file.add", &t!("print-add-files"));
        let folders = FOLDERS.map(|(code, name)| (code.to_string(), crate::i18n::text(name, None)));
        if frame::choice(ui, "print-folder", 170., &mut self.folder, &folders) {
            self.forget();
        }
        kit::filter(ui, &mut self.filter, &t!("print-file-filter"), 150.);
        if files {
            self.picking = Some((Pick::Files, host::pick(&t!("print-add-files-title"), Pick::Files)));
        } else if folder {
            self.picking = Some((Pick::Folders, host::pick(&t!("print-add-folder-title"), Pick::Folders)));
        }
        let Some((what, picked)) = self.picking.as_mut().and_then(|(what, p)| Some((*what, p.take()?))) else { return };
        self.picking = None;
        let files = match what {
            Pick::File | Pick::Files => picked,
            Pick::Folders => kit::files_under(picked),
        };
        if files.is_empty() {
            return;
        }
        // The server names each file from the name inside an NSInterop
        // file, or else from the file's name.
        let jobs = files
            .into_iter()
            .map(|f| {
                let name = kit::file_name(&f);
                kit::Job { label: name.clone(), method: "print.file.add", params: json!({"printer": p.name, "folder": self.folder, "name": name}), file: Some(f), parts: false }
            })
            .collect();
        self.adding = kit::Batch::new(&t!("print-adding-files"), jobs);
    }

    /// The files; true when some were just added.
    pub fn show(&mut self, ui: &mut egui::Ui, here: &mut Here, p: &Printer) -> bool {
        match here.allowed("print.files") {
            Allowed::Yes => {}
            other @ (Allowed::Scope(_) | Allowed::Missing | Allowed::Unknown) => {
                frame::padded(ui, |ui| kit::unavailable(ui, kit::Subject::Files, other));
                return false;
            }
        }
        let read = json!({"printer": p.name, "folder": self.folder});
        let added = self.adding.pump(here.conn);
        if added {
            self.list.request(here.conn, "print.files", read.clone());
        }
        self.list.keep_fresh(here.conn, "print.files", read, Duration::from_secs(10));
        let n = self.adding.succeeded();
        if n > 0 || self.adding.running() || self.adding.finished() {
            let dismissed = frame::padded(ui, |ui| self.adding.show(ui, &t!("print-added-files", count = n)));
            if dismissed {
                self.adding = kit::Batch::default();
            }
        }
        let Some(all) = self.list.show(ui) else { return added };
        let mut rows: Vec<&PrintFile> = all.iter().filter(|f| kit::matches(&self.filter, &f.name)).collect();
        self.sort.apply(&mut rows, |f, c| match c {
            0 => kit::text_key(&f.name),
            1 => kit::SortKey::Number(f.bytes as f64),
            _ => kit::SortKey::Number(f.created as f64),
        });
        let selected = rows.iter().position(|f| Some(&f.name) == self.selected.as_ref());
        let columns = [Col::rest(t!("print-col-file")), Col::new(t!("print-col-size"), 100.).right(), Col::new(t!("print-col-added"), 100.).right()];
        let clicked = Grid::new("print-files", &columns).sort(&mut self.sort).selected(selected).show(ui, rows.len(), |r, c, ui| {
            let Some(f) = rows.get(r) else { return };
            match c {
                0 => frame::right(ui, |ui| {
                    if f.encrypted {
                        ui.colored_label(style::error(ui.visuals()), t!("print-font-encrypted"));
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.label(widgets::strong(ui, &f.name)).on_hover_text(&f.name));
                }),
                1 => drop(ui.label(kit::bytes(f.bytes as f64))),
                _ => drop(ui.label(kit::when(f.created)).on_hover_text(kit::stamp(f.created))),
            }
        });
        if let Some(f) = clicked.row.and_then(|r| rows.get(r)) {
            self.selected = Some(f.name.clone());
        }
        added
    }
}
