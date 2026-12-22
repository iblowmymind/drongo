//! Imaging a queued document: its pages, the break page before it and the
//! error page after it, on the printer it has, kept as a PDF.

use super::*;
use crate::print::interpress::{self, font::FontLibrary, Answer, Asked, Environment, Medium, Warning};
use crate::print::laser4045::{self, Laser4045};
use crate::print::pages::{self, Sheet};
use crate::print::{pdf, Page, MAX_JOB_PAGES};
use std::cell::RefCell;
use std::collections::HashMap;

/// Pages that go out together, on one paper.
struct Set<'a> {
    paper: Paper,
    pages: &'a [Page],
}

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

    fn image(&self, master: &[u8], paper: Paper, canvas: CanvasPixels, values: interpress::Values) -> std::result::Result<(Vec<Page>, Vec<Warning>), interpress::Error> {
        let medium = Medium::from(paper);
        let files = |name: &str| self.file(name);
        let env = self.environment(medium, canvas, &files, values);
        let mut pages = Vec::new();
        let warnings = interpress::image(master, &env, &mut |r| pages.push(r.into_page(medium.dpi() as f32)))?;
        Ok((pages, warnings))
    }

    /// The break page: the design chosen for it, or Drongo's own if there
    /// is none or it does not come out.
    fn break_page(&self, sheet: &Sheet, paper: Paper) -> Vec<Page> {
        let s = &self.printer.settings;
        let values = |asked: Asked, name: &str| pages::value(sheet, paper, asked, name);
        let designed = s.banner_master.as_ref().and_then(|name| {
            let master = self.spooler.data_file(&self.printer.name, Folder::BreakPages, name).or_else(|| self.spooler.fetched(self.remote.as_ref()?, Folder::BreakPages, name))?;
            let (mut pages, _) = self.image(&master, paper, CanvasPixels::AsSent, &values).ok()?;
            pages.truncate(1);
            (!pages.is_empty()).then_some(pages)
        });
        designed.unwrap_or_else(|| self.own(&pages::break_page(sheet, paper), paper))
    }

    /// The pages of a master Drongo made itself.
    fn own(&self, master: &[u8], paper: Paper) -> Vec<Page> {
        self.image(master, paper, CanvasPixels::AsSent, &|_, _| None::<Answer>).map(|(pages, _)| pages).unwrap_or_default()
    }
}

/// What a document is printed on: the paper it asked for, if the printer
/// holds it.
pub(super) fn paper(p: &Printer, d: &Document) -> Paper {
    d.options.paper.filter(|x| p.papers().contains(x)).unwrap_or(p.settings.paper)
}

/// The sets in the order they print, as one PDF.  Two-sided, every set
/// begins a sheet of its own.
fn assemble(title: &str, model: Model, plex: Plex, sets: &[Set]) -> Vec<u8> {
    let mut out: Vec<(Paper, Page)> = Vec::new();
    for set in sets {
        if out.len() >= MAX_JOB_PAGES {
            break;
        }
        let printed = match model {
            Model::Laser4045 => through_4045(title, set.pages),
            Model::TrueColor => set.pages.to_vec(),
        };
        let odd = printed.len() % 2 == 1;
        out.extend(printed.into_iter().map(|p| (set.paper, p)));
        if odd && plex != Plex::Simplex {
            out.push((set.paper, Page::Text { lines: Vec::new(), cpi: 10.0, lpi: 6.0 }));
        }
    }
    out.truncate(MAX_JOB_PAGES);
    pdf::write_sheets(title, &out, plex)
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
        let paper = paper(&p, d);
        let outcome = match std::fs::read(self.spool_file(d)) {
            Err(e) => Err(("cannot be processed and has been aborted", e.to_string())),
            Ok(m) => imaging.image(&m, paper, d.options.canvas, &|_, _| None).map_err(|e| ("is a badly structured Interpress master and has been aborted", e.to_string())),
        };
        match self.document(d.id)?.map(|x| x.status) {
            // Stopped immediately: it waits in the queue again.
            Some(Status::Pending) => return Ok(()),
            Some(Status::InProgress) => {}
            _ => return Ok(()),
        }
        let _ = std::fs::remove_file(self.spool_file(d));
        let (pages, warnings) = match outcome {
            Err((what, why)) => return self.abort(d, what, &why),
            Ok(x) => x,
        };
        let chosen = &pages[d.options.pages.map_or(0..pages.len(), |range| selected(range, pages.len()))];
        let copies = d.copies.min(MAX_COPIES);
        let sheet = Sheet {
            document: &d.name,
            sender: &d.sender,
            recipient: if d.options.recipient.is_empty() { &d.sender } else { &d.options.recipient },
            message: &d.options.message,
            submitted: self.local(d.submitted).date_string(),
            printed: self.local(crate::store::now_unix()).date_string(),
            printer: p.name.split(':').next().unwrap_or(""),
            copies,
            pages: chosen.len(),
            warnings: &warnings,
            detail: set.banner_detail,
        };
        let banner_paper = set.banner_paper.unwrap_or(paper);
        let banner = if d.is_test_pattern() || set.banner == Banner::Suppressed { Vec::new() } else { imaging.break_page(&sheet, banner_paper) };
        let error_paper = set.error_paper.unwrap_or(paper);
        let errors = match set.error_page {
            ErrorPage::Printed(detail) if !warnings.is_empty() && !d.is_test_pattern() => imaging.own(&pages::error_page(&sheet, detail, error_paper), error_paper),
            _ => Vec::new(),
        };
        let mut sets = Vec::new();
        for copy in 0..copies {
            if copy == 0 || set.banner == Banner::EveryCopy {
                sets.push(Set { paper: banner_paper, pages: &banner });
            }
            sets.push(Set { paper, pages: chosen });
            // The error page goes with the first copy.
            if copy == 0 {
                sets.push(Set { paper: error_paper, pages: &errors });
            }
        }
        sets.retain(|s| !s.pages.is_empty());
        let plex = if d.options.two_sided && set.plex == Plex::Simplex { Plex::Duplex } else { set.plex };
        let pdf = assemble(&d.name, p.model, plex, &sets);
        std::fs::create_dir_all(self.dir(&d.printer).join("hist"))?;
        crate::fs::write_atomic(&self.history_file(d), &pdf)?;
        if !d.is_test_pattern() {
            self.count_all(&d.printer, Stat::Pages, chosen.len() as u64 * u64::from(copies));
        }
        let told: Vec<String> = warnings.iter().map(Warning::to_string).collect();
        self.set_status(d.id, if told.is_empty() { Status::Completed } else { Status::CompletedWithWarning }, &told.join("; "), chosen.len() as u32)
    }
}
