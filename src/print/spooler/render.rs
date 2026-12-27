//! Imaging a queued document: its pages, the break page before it and the
//! error page after it, on the printer it has, kept as a PDF.

use super::*;
use crate::print::interpress::{self, font::FontLibrary, BreakPage, Environment, Imaged, Medium, Printed, Request, Warning};
use crate::print::laser4045::{self, Laser4045};
use crate::print::pages::{self, Sheet};
use xerox_documents::reading::Line;
use crate::print::{pdf, Page, MAX_JOB_PAGES};
use std::cell::RefCell;
use std::collections::HashMap;

/// A page as it is printed, and what it says.
struct Side {
    page: Page,
    text: Vec<Line>,
}

/// A side of a sheet as it goes out.
#[derive(Clone, Copy)]
struct Sided<'a> {
    paper: Paper,
    plex: Plex,
    side: &'a Side,
}

/// The most characters of a master's message to the operator.
const MAX_MESSAGE: usize = 200;

/// What a printer images with, for one document.
pub(super) struct Imaging<'a> {
    spooler: &'a Spooler,
    printer: &'a Printer,
    fonts: FontLibrary,
    remote: Option<RemoteDirectory>,
    /// The files its masters have asked for so far.
    files: RefCell<HashMap<String, Option<Vec<u8>>>>,
}

impl<'a> Imaging<'a> {
    pub(super) fn of(spooler: &'a Spooler, printer: &'a Printer) -> Result<Imaging<'a>> {
        Ok(Imaging {
            spooler,
            printer,
            fonts: FontLibrary::load_dir(&spooler.folder_dir(&printer.name, Folder::Fonts)).with_substitution(&printer.settings.substitution),
            remote: spooler.remote_directory(&printer.name)?,
            files: RefCell::default(),
        })
    }

    /// The file a master names, looked for once.
    pub(super) fn file(&self, name: &str) -> Option<Vec<u8>> {
        self.files.borrow_mut().entry(name.to_ascii_lowercase()).or_insert_with(|| self.spooler.inserted(&self.printer.name, self.remote.as_ref(), name)).clone()
    }

    pub(super) fn environment<'e>(&'e self, medium: Medium, canvas: CanvasPixels, files: &'e dyn Fn(&str) -> Option<Vec<u8>>, values: interpress::Values<'e>) -> Environment<'e> {
        Environment { fonts: &self.fonts, medium, colors: self.printer.model.colors(), canvas, files, values }
    }

    /// A document's pages, each once, and how its copies are made of them.
    fn print(&self, master: &[u8], paper: Paper, canvas: CanvasPixels, request: &Request) -> std::result::Result<(Vec<Side>, Printed), interpress::Error> {
        self.imaged(paper, canvas, &|_, _| None, |env, page| interpress::print(master, env, request, page))
    }

    /// The pages of a master that goes with a document.
    fn image(&self, master: &[u8], paper: Paper, values: interpress::Values) -> Option<Vec<Side>> {
        self.imaged(paper, CanvasPixels::AsSent, values, |env, page| interpress::print(master, env, &Request::plain(paper), page)).ok().map(|(pages, _)| pages)
    }

    fn imaged<T>(&self, paper: Paper, canvas: CanvasPixels, values: interpress::Values, f: impl FnOnce(&Environment, &mut dyn FnMut(Imaged)) -> std::result::Result<T, interpress::Error>) -> std::result::Result<(Vec<Side>, T), interpress::Error> {
        let files = |name: &str| self.file(name);
        let env = self.environment(Medium::from(paper), canvas, &files, values);
        let mut pages = Vec::new();
        let done = f(&env, &mut |p| pages.push(Side { page: p.raster.into_page(p.medium.dpi() as f32), text: p.text }))?;
        Ok((pages, done))
    }

    /// The break page: the design chosen for it, or Drongo's own if there
    /// is none or it does not come out, which the server log then says as
    /// SDS 14's (`StatusHandlerMsgUtilityImpl`).
    fn break_page(&self, sheet: &Sheet, paper: Paper) -> Vec<Side> {
        let own = || self.own(&pages::break_page(sheet, paper), paper);
        let Some(name) = &self.printer.settings.banner_master else { return own() };
        let note = |why| {
            if sheet.copy == 1 {
                self.spooler.note(why);
            }
        };
        let file = self.spooler.data_file(&self.printer.name, Folder::BreakPages, name);
        let Some(master) = file.or_else(|| self.spooler.fetched(self.remote.as_ref()?, Folder::BreakPages, name)) else {
            note("**Cannot find Break Page file.");
            return own();
        };
        let mut pages = self.image(&master, paper, &|asked, name| pages::value(sheet, paper, asked, name)).unwrap_or_default();
        if pages.is_empty() {
            note("**The Break Page file does not contain valid Interpress instructions.");
            return own();
        }
        pages.truncate(1);
        pages
    }

    /// The pages of a master Drongo made itself.
    fn own(&self, master: &[u8], paper: Paper) -> Vec<Side> {
        self.image(master, paper, &|_, _| None).unwrap_or_default()
    }
}

/// How many of a document's troubles its status names.
const MAX_TOLD: usize = 50;

/// What a document's request asks of its printing, and what the printer has.
pub(super) fn request(p: &Printer, d: &Document) -> Request {
    let two_sided = |on| if on { Plex::Duplex } else { Plex::Simplex };
    Request { copies: d.copies, pages: d.options.pages, plex: d.options.two_sided.map(two_sided), paper: d.options.paper, own_plex: p.settings.plex, papers: p.papers() }
}

/// The sets in the order they print, as one PDF.  In one with sheets
/// printed on both sides, every set begins a sheet of its own, as does a
/// side on another paper, and a side printed by itself has a blank back.
fn assemble(title: &str, sets: &[Vec<Sided>]) -> Vec<u8> {
    let blank = Side { page: Page::Text { lines: Vec::new(), cpi: 10.0, lpi: 6.0 }, text: Vec::new() };
    let plex = sets.iter().flatten().map(|s| s.plex).find(|p| *p != Plex::Simplex).unwrap_or(Plex::Simplex);
    let mut out: Vec<(Paper, &Side)> = Vec::new();
    for set in sets {
        let mut open: Option<Sided> = None;
        for &side in set {
            if out.len() >= MAX_JOB_PAGES {
                break;
            }
            // The back of a sheet begun, or a sheet of its own.
            open = match open {
                Some(front) if side.paper == front.paper && side.plex == front.plex && side.plex != Plex::Simplex => None,
                Some(front) => {
                    out.push((front.paper, &blank));
                    Some(side)
                }
                None => Some(side),
            };
            out.push((side.paper, side.side));
            if plex == Plex::Simplex {
                open = None;
            }
        }
        if let Some(front) = open {
            out.push((front.paper, &blank));
        }
    }
    out.truncate(MAX_JOB_PAGES);
    let sheets: Vec<pdf::Sheet> = out.into_iter().map(|(paper, s)| pdf::Sheet { paper, page: &s.page, text: &s.text }).collect();
    pdf::write_sheets(title, &sheets, plex)
}

/// What goes out before or after a document.
fn around(sides: &[Side], paper: Paper, plex: Plex) -> Vec<Sided<'_>> {
    sides.iter().map(|side| Sided { paper, plex, side }).collect()
}

/// Pages as the printer's engine makes them.
fn engine(title: &str, model: Model, sides: Vec<Side>) -> Vec<Side> {
    match model {
        Model::Laser4045 => {
            let (pages, texts): (Vec<Page>, Vec<Vec<Line>>) = sides.into_iter().map(|s| (s.page, s.text)).unzip();
            through_4045(title, &pages).into_iter().zip(texts).map(|(page, text)| Side { page, text }).collect()
        }
        Model::TrueColor => sides,
    }
}

/// What the 4045 makes of black pages sent to it as bitmaps.
fn through_4045(title: &str, pages: &[Page]) -> Vec<Page> {
    let bitmaps: Vec<(usize, usize, &[u8])> = pages.iter().filter_map(|p| if let Page::Raster { width, height, bits, .. } = p { Some((*width as usize, *height as usize, bits.as_slice())) } else { None }).collect();
    let mut engine = Laser4045::keeping(title);
    engine.write(&laser4045::bitmap_stream(&bitmaps));
    engine.take_jobs().into_iter().flat_map(|j| j.pages).collect()
}

impl Spooler {
    pub(super) fn render(&self, d: &Document) -> Result<()> {
        let p = self.printer(&d.printer)?.ok_or_else(|| Error::Io(std::io::Error::other("no such printer")))?;
        if p.power == Power::Low {
            // A printer in low power wakes for the next document.
            self.set_power(&p.name, Power::Full)?;
        }
        let set = &p.settings;
        let imaging = Imaging::of(self, &p)?;
        let asked = request(&p, d);
        let outcome = match std::fs::read(self.spool_file(d)) {
            Err(e) => Err(("cannot be processed and has been aborted", e.to_string())),
            Ok(m) => imaging.print(&m, set.paper, d.options.canvas, &asked).map_err(|e| ("is a badly structured Interpress master and has been aborted", e.to_string())),
        };
        match self.document(d.id)?.map(|x| x.status) {
            // Stopped immediately: it waits in the queue again.
            Some(Status::Pending) => return Ok(()),
            Some(Status::InProgress) => {}
            _ => return Ok(()),
        }
        let _ = std::fs::remove_file(self.spool_file(d));
        let (pages, Printed { copies: printed, instructions, warnings, unreported }) = match outcome {
            Err((what, why)) => return self.abort(d, what, &why),
            Ok(x) => x,
        };
        let pages = engine(&d.name, p.model, pages);
        let first = printed.first().map_or(&[][..], Vec::as_slice);
        let (copies, sides) = (printed.len() as u32, first.len());
        let each = set.banner == Banner::EveryCopy;
        let printed_errors = !warnings.is_empty() && !d.is_test_pattern() && set.error_page != ErrorPage::Suppressed;
        let sheet = Sheet {
            document: if d.name.is_empty() { &instructions.about.name } else { &d.name },
            sender: &d.sender,
            recipient: if d.options.recipient.is_empty() { &d.sender } else { &d.options.recipient },
            message: &d.options.message,
            about: instructions.about.clone(),
            submitted: self.local(d.options.clock.unix_out(d.submitted)).date_string(),
            printed: self.local(d.options.clock.unix_out(crate::store::now_unix())).date_string(),
            printer: p.name.split(':').next().unwrap_or(""),
            copies,
            copy: 1,
            errors_apart: printed_errors && each && copies > 1,
            pages: sides,
            warnings: &warnings,
            unreported,
            detail: match instructions.break_page {
                Some(BreakPage::Said(detail)) => detail,
                Some(BreakPage::None) | None => set.banner_detail,
            },
        };
        // What goes around a document is on its paper and printed as it is.
        let (paper, plex) = first.first().map_or((set.paper, set.plex), |s| (s.paper, s.plex));
        let banner_paper = set.banner_paper.unwrap_or(paper);
        let none = d.is_test_pattern() || set.banner == Banner::Suppressed || instructions.break_page == Some(BreakPage::None);
        // A design can name the copy it is before, so that each has its own.
        let designs = if each && set.banner_master.is_some() { copies.max(1) } else { 1 };
        let banners: Vec<Vec<Side>> = if none { Vec::new() } else { (1..=designs).map(|copy| engine(&d.name, p.model, imaging.break_page(&Sheet { copy, ..sheet.clone() }, banner_paper))).collect() };
        let error_paper = set.error_paper.unwrap_or(paper);
        let errors = match set.error_page {
            ErrorPage::Printed(detail) if printed_errors => engine(&d.name, p.model, imaging.own(&pages::error_page(&sheet, detail, error_paper), error_paper)),
            _ => Vec::new(),
        };
        let mut sets = Vec::new();
        for copy in 0..printed.len().max(1) {
            if let Some(banner) = banners.get(copy).or_else(|| banners.first()).filter(|_| copy == 0 || each) {
                sets.push(around(banner, banner_paper, plex));
            }
            let sides = printed.get(copy).into_iter().flatten();
            sets.push(sides.filter_map(|s| Some(Sided { paper: s.paper, plex: s.plex, side: pages.get(s.image)? })).collect());
            // The error page goes with the first copy.
            if copy == 0 {
                sets.push(around(&errors, error_paper, plex));
            }
        }
        let pdf = assemble(&d.name, &sets);
        std::fs::create_dir_all(self.dir(&d.printer).join("hist"))?;
        crate::fs::write_atomic(&self.history_file(d), &pdf)?;
        if !d.is_test_pattern() {
            self.count_all(&d.printer, Stat::Pages, printed.iter().map(Vec::len).sum::<usize>() as u64);
        }
        for message in [&instructions.about.start_message, &instructions.about.end_message] {
            if !message.is_empty() {
                let message: String = message.chars().filter(|c| !c.is_control()).take(MAX_MESSAGE).collect();
                self.say(&d.printer, &format!("has a message from {}: {message}", d.name));
            }
        }
        self.db.lock().execute("UPDATE documents SET copies = ?2 WHERE id = ?1", params![d.id, copies])?;
        let told: Vec<String> = warnings.iter().take(MAX_TOLD).map(Warning::to_string).collect();
        self.set_status(d.id, if told.is_empty() { Status::Completed } else { Status::CompletedWithWarning }, &told.join("; "), sides as u32)
    }
}
