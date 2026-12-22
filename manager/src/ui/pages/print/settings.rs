//! A printer's settings tab: what is saved together with Save, and the
//! two that are set by themselves (the remote directory and the Print
//! Service it sends its documents on to).

use super::super::super::kit::Here;
use super::super::super::{frame, widgets};
use super::Dialog;
use crate::model::{Banner, Detail, ErrorPage, OnRun, Plex, Printer, PrinterSettings, PRINTER_MODELS};
use crate::saved::PrinterAction;
use eframe::egui;

/// A control's width in the form.
const WIDTH: f32 = 200.;

/// The most papers a printer holds beside its own (the server's
/// `MAX_PAPERS`).
const MAX_PAPERS: usize = 8;

/// A printer model's name.
pub(super) fn model_label(code: &str) -> String {
    PRINTER_MODELS.iter().find(|(c, _)| *c == code).map_or_else(|| code.to_string(), |(_, t)| crate::i18n::text(t, None))
}

/// A paper's label; the name sent to the server stays as it is.
pub(super) fn paper_label(paper: &str) -> String {
    match paper {
        "Letter" => t!("print-paper-letter"),
        "Legal" => t!("print-paper-legal"),
        "A4" => t!("print-paper-a4"),
        other => match other.split_once('x').filter(|(w, _)| w.parse::<f32>().is_ok()) {
            Some((width, length)) => t!("print-paper-other", width = width, length = length),
            None => other.to_string(),
        },
    }
}

fn substitution_label(family: &str) -> String {
    match family {
        "Modern" => t!("print-substitution-modern"),
        "Classic" => t!("print-substitution-classic"),
        other => other.to_string(),
    }
}

fn action_label(a: PrinterAction) -> String {
    match a {
        PrinterAction::Print => t!("print-action-print"),
        PrinterAction::Dialog => t!("print-action-dialog"),
        PrinterAction::None => t!("print-action-none"),
    }
}

/// Choices of papers, those of `also` that are no named size with them.
fn papers<'a>(sizes: &[String], also: impl Iterator<Item = &'a str>) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = sizes.iter().map(|p| (p.clone(), paper_label(p))).collect();
    for p in also {
        if !p.is_empty() && !all.iter().any(|(x, _)| x == p) {
            all.push((p.to_string(), paper_label(p)));
        }
    }
    all
}

/// The settings that Save sends, and under them those set by themselves;
/// `designs` are the files of the printer's break page folder.
pub(super) fn show(ui: &mut egui::Ui, here: &mut Here, p: &Printer, x: &mut PrinterSettings, designs: &[String], dialog: &mut Dialog) {
    ui.add_enabled_ui(here.may("print.printer.set"), |ui| {
        frame::row_of(ui, 2, |ui, n| match n {
            0 => widgets::form(ui, "printer-a", |ui| printing(ui, p, x, dialog)),
            _ => widgets::form(ui, "printer-b", |ui| pages(ui, p, x, designs)),
        });
    });
    widgets::divider(ui, crate::ui::style::PAD);
    widgets::form(ui, "printer-c", |ui| elsewhere(ui, here, p, dialog));
}

/// What a printer prints on and with.
fn printing(ui: &mut egui::Ui, p: &Printer, x: &mut PrinterSettings, dialog: &mut Dialog) {
    let models: Vec<(String, String)> = PRINTER_MODELS.iter().map(|(c, _)| ((*c).to_string(), model_label(c))).collect();
    widgets::row(ui, &t!("print-col-type"), |ui| frame::choice(ui, "model", WIDTH, &mut x.model, &models));
    let was = x.paper.clone();
    let mut all = papers(&p.sizes, x.papers.iter().map(String::as_str).chain([was.as_str()]));
    if widgets::row(ui, &t!("print-col-paper"), |ui| frame::choice(ui, "paper", WIDTH, &mut x.paper, &all)) {
        x.papers.retain(|p| *p != x.paper);
    }
    let mut gone = None;
    let mut label = t!("print-row-papers");
    for (n, paper) in x.papers.iter().enumerate() {
        widgets::row(ui, &std::mem::take(&mut label), |ui| {
            ui.label(paper_label(paper));
            if ui.button(t!("print-remove-paper")).clicked() {
                gone = Some(n);
            }
        });
    }
    if let Some(n) = gone {
        x.papers.remove(n);
    }
    all.retain(|(code, _)| *code != x.paper && !x.papers.contains(code));
    widgets::row(ui, &label, |ui| {
        let r = frame::menu_button(ui, x.papers.len() < MAX_PAPERS, &t!("print-add-paper"));
        egui::Popup::menu(&r).show(|ui| {
            egui::ScrollArea::vertical().max_height(320.).show(ui, |ui| {
                if widgets::menu_item(ui, t!("print-other-size"), true).clicked() {
                    *dialog = Dialog::PaperSize { width: String::new(), length: String::new() };
                }
                for (code, name) in &all {
                    if widgets::menu_item(ui, name.as_str(), true).clicked() {
                        x.papers.push(code.clone());
                    }
                }
            });
        });
    });
    let sides = [(Plex::Simplex, t!("print-plex-simplex")), (Plex::Duplex, t!("print-plex-duplex")), (Plex::Tumble, t!("print-plex-tumble"))];
    widgets::row(ui, &t!("print-row-plex"), |ui| frame::choice(ui, "plex", WIDTH, &mut x.plex, &sides));
    let families: Vec<(String, String)> = p.families.iter().map(|f| (f.clone(), substitution_label(f))).collect();
    widgets::row(ui, &t!("print-row-substitution"), |ui| frame::choice(ui, "substitution", WIDTH, &mut x.substitution, &families));
    let on_run = [(OnRun::Start, t!("print-on-run-start")), (OnRun::Wait, t!("print-on-run-wait"))];
    widgets::row(ui, &t!("print-row-on-run"), |ui| frame::choice(ui, "on-run", WIDTH, &mut x.on_run, &on_run));
}

/// The pages a printer adds: its banner and its error page.
fn pages(ui: &mut egui::Ui, p: &Printer, x: &mut PrinterSettings, designs: &[String]) {
    let own = |now: &str| {
        let mut all = papers(&p.sizes, x.papers.iter().map(String::as_str).chain([x.paper.as_str(), now]));
        all.insert(0, (String::new(), t!("print-paper-document")));
        all
    };
    let (banner_papers, error_papers) = (own(&x.banner_paper), own(&x.error_paper));
    let banners = [(Banner::Copy, t!("print-banner-copy")), (Banner::Set, t!("print-banner-set")), (Banner::None, t!("print-banner-none"))];
    widgets::row(ui, &t!("print-row-banner"), |ui| frame::choice(ui, "banner", WIDTH, &mut x.banner, &banners));
    if x.banner != Banner::None {
        let details = [(Detail::Terse, t!("print-detail-terse")), (Detail::Verbose, t!("print-detail-verbose"))];
        widgets::row(ui, &t!("print-row-banner-detail"), |ui| frame::choice(ui, "banner-detail", WIDTH, &mut x.banner_detail, &details));
        widgets::row(ui, &t!("print-row-banner-paper"), |ui| frame::choice(ui, "banner-paper", WIDTH, &mut x.banner_paper, &banner_papers));
        let mut masters = vec![(String::new(), t!("print-banner-built-in"))];
        masters.extend(designs.iter().map(|d| (d.clone(), d.clone())));
        if !masters.iter().any(|(d, _)| *d == x.banner_master) {
            masters.push((x.banner_master.clone(), x.banner_master.clone()));
        }
        widgets::row(ui, &t!("print-row-banner-master"), |ui| frame::choice(ui, "banner-master", WIDTH, &mut x.banner_master, &masters));
    }
    let errors = [(ErrorPage::None, t!("print-banner-none")), (ErrorPage::Terse, t!("print-detail-terse")), (ErrorPage::Verbose, t!("print-detail-verbose"))];
    widgets::row(ui, &t!("print-row-error-page"), |ui| frame::choice(ui, "error-page", WIDTH, &mut x.error_page, &errors));
    if x.error_page != ErrorPage::None {
        widgets::row(ui, &t!("print-row-error-paper"), |ui| frame::choice(ui, "error-paper", WIDTH, &mut x.error_paper, &error_papers));
    }
}

/// Where a printer finds files and sends documents, and what this computer
/// does with those it finishes.
fn elsewhere(ui: &mut egui::Ui, here: &mut Here, p: &Printer, dialog: &mut Dialog) {
    widgets::row(ui, &t!("print-row-directory"), |ui| {
        let d = p.directory.clone().unwrap_or_default();
        ui.label(match (d.path.is_empty(), d.user.is_empty()) {
            (true, _) => t!("print-directory-none"),
            (false, true) => d.path.clone(),
            (false, false) => t!("print-directory-as", path = &d.path, user = &d.user),
        });
        if here.button(ui, "print.printer.directory", &t!("print-change")) {
            *dialog = Dialog::Directory { printer: p.name.clone(), path: d.path, user: d.user, password: String::new() };
        }
    });
    widgets::row(ui, &t!("print-row-target"), |ui| {
        let t = p.target.clone().unwrap_or_default();
        let name = if t.name.is_empty() { t.address } else { t.name };
        ui.label(if name.is_empty() { t!("print-target-none") } else { name.clone() });
        if here.button(ui, "print.printer.target", &t!("print-change")) {
            *dialog = Dialog::Target { printer: p.name.clone(), target: name };
        }
    });
    // Kept by the manager, not the server.
    widgets::row(ui, &t!("print-row-default-action"), |ui| {
        let mut a = here.printer_actions.get(&p.name).copied().unwrap_or_default();
        let actions = PrinterAction::ALL.map(|a| (a, action_label(a)));
        let picked = ui.scope(|ui| frame::choice(ui, "action", WIDTH, &mut a, &actions));
        picked.response.on_hover_text(t!("print-default-action-hint"));
        match (picked.inner, a) {
            (false, _) => {}
            (true, PrinterAction::None) => drop(here.printer_actions.remove(&p.name)),
            (true, a) => drop(here.printer_actions.insert(p.name.clone(), a)),
        }
    });
}

/// A sheet's size as it was typed in millimeters, as the server names it.
pub(super) fn paper_size(width: &str, length: &str) -> Option<String> {
    let mm = |s: &str| s.trim().parse::<f32>().ok().filter(|n| n.is_finite() && *n > 0.);
    Some(format!("{}x{}", mm(width)?, mm(length)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_settings_changed_are_sent() {
        let was = PrinterSettings { paper: "A4".into(), ..PrinterSettings::default() };
        assert!(was.changes(&was).is_empty());
        let now = PrinterSettings { papers: vec!["Legal".into()], plex: Plex::Tumble, ..was.clone() };
        assert_eq!(serde_json::Value::from(now.changes(&was)), serde_json::json!({"papers": ["Legal"], "plex": "tumble"}));
    }

    #[test]
    fn a_sheet_of_another_size_is_named_by_its_millimeters() {
        assert_eq!(paper_size(" 100", "215.9").as_deref(), Some("100x215.9"));
        assert_eq!(paper_size("100", ""), None);
        assert_eq!(paper_size("-1", "5"), None);
        assert_ne!(paper_label("100x215.9"), "100x215.9");
        assert_eq!(paper_label("JISB5"), "JISB5");
    }
}
