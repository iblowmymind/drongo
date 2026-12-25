//! How a Print Service's printers are set: their paper, break and error
//! pages, sides, model and state.

use super::interpress::raster::Colors;
use super::Paper;

/// Whether a printer takes documents (queuing) and prints them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Switch {
    /// Started by whom; empty when it was never stopped.
    Started { by: String },
    /// Stopped by whom, and why.
    Stopped { by: String, reason: String },
}

impl Switch {
    pub fn is_started(&self) -> bool {
        matches!(self, Switch::Started { .. })
    }

    /// Who turned it so, and the reason a stop was given: as a printer's
    /// row keeps them.
    pub(super) fn columns(&self) -> (&str, Option<&str>) {
        match self {
            Switch::Started { by } => (by, None),
            Switch::Stopped { by, reason } => (by, Some(reason)),
        }
    }
}

/// A printer: its state, and how it is set to print.
#[derive(Clone, Debug, PartialEq)]
pub struct Printer {
    /// "object:domain:organization".
    pub name: String,
    /// Which of the server's printers it is, from 1, for as long as there
    /// is one: its own processor number is made from it
    /// (`xns::idp::printer_host`).
    pub number: u16,
    pub queuing: Switch,
    pub printing: Switch,
    pub power: Power,
    pub model: Model,
    pub settings: Settings,
}

impl Printer {
    /// Every paper it holds, the one it prints on by default first.
    pub fn papers(&self) -> Vec<Paper> {
        let s = &self.settings;
        std::iter::once(s.paper).chain(s.papers.iter().copied().filter(|p| *p != s.paper)).collect()
    }
}

/// How a printer is set to print (SDS 14's Change Interpress Parameters
/// and Change Service Profile, Services 10's Set Parameters).
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The paper a document that asks for none is printed on.
    pub paper: Paper,
    /// The other papers it holds.
    pub papers: Vec<Paper>,
    /// The family printed for a font the printer lacks.
    pub substitution: String,
    pub banner: Banner,
    pub banner_detail: Detail,
    /// The design in the Break Pages folder; Drongo's own if none.
    pub banner_master: Option<String>,
    /// Its paper; the document's if none.
    pub banner_paper: Option<Paper>,
    pub error_page: ErrorPage,
    /// Its paper; the document's if none.
    pub error_paper: Option<Paper>,
    pub plex: Plex,
    pub on_run: OnRun,
}

/// The most papers a printer holds besides the default.
pub const MAX_PAPERS: usize = 8;

impl Settings {
    /// Keep only the papers `model` takes, and each once.
    pub fn fit(&mut self, model: Model) {
        if !model.takes(&self.paper) {
            self.paper = Paper::LETTER;
        }
        let mut papers: Vec<Paper> = Vec::new();
        for p in self.papers.drain(..) {
            if p != self.paper && model.takes(&p) && !papers.contains(&p) && papers.len() < MAX_PAPERS {
                papers.push(p);
            }
        }
        self.papers = papers;
        for p in [&mut self.banner_paper, &mut self.error_paper] {
            *p = p.filter(|p| model.takes(p));
        }
    }
}

/// How much a break page or an error page says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    Terse,
    Verbose,
}

impl Detail {
    pub const ALL: [Detail; 2] = [Detail::Terse, Detail::Verbose];

    pub fn text(self) -> &'static str {
        match self {
            Detail::Terse => "Terse",
            Detail::Verbose => "Verbose",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Detail::Terse => "terse",
            Detail::Verbose => "verbose",
        }
    }

    pub fn parse(s: &str) -> Option<Detail> {
        Detail::ALL.into_iter().find(|d| d.code() == s)
    }
}

/// Whether a page listing a document's errors follows it when it has any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorPage {
    Printed(Detail),
    Suppressed,
}

impl ErrorPage {
    pub const ALL: [ErrorPage; 3] = [ErrorPage::Printed(Detail::Terse), ErrorPage::Printed(Detail::Verbose), ErrorPage::Suppressed];

    pub fn text(self) -> &'static str {
        match self {
            ErrorPage::Printed(d) => d.text(),
            ErrorPage::Suppressed => "Suppressed",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            ErrorPage::Printed(d) => d.code(),
            ErrorPage::Suppressed => "none",
        }
    }

    pub fn parse(s: &str) -> Option<ErrorPage> {
        ErrorPage::ALL.into_iter().find(|e| e.code() == s)
    }
}

/// The sides of a sheet a document is printed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plex {
    Simplex,
    /// Both sides, turned over the long edge.
    Duplex,
    /// Both sides, turned over the short edge.
    TumbleDuplex,
}

impl Plex {
    pub const ALL: [Plex; 3] = [Plex::Simplex, Plex::Duplex, Plex::TumbleDuplex];

    pub fn text(self) -> &'static str {
        match self {
            Plex::Simplex => "Simplex",
            Plex::Duplex => "Duplex",
            Plex::TumbleDuplex => "Tumble Duplex",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Plex::Simplex => "simplex",
            Plex::Duplex => "duplex",
            Plex::TumbleDuplex => "tumble",
        }
    }

    pub fn parse(s: &str) -> Option<Plex> {
        Plex::ALL.into_iter().find(|p| p.code() == s)
    }
}

/// What a printer does when the Print Service is run (Start Service After
/// Running?).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnRun {
    /// It goes on as it was left.
    Start,
    /// It waits, queuing and printing stopped, until it is started.
    Wait,
}

/// The printer a Print Service prints on.  The default is what a printer
/// is when it is added, wherever it is added.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Model {
    /// Black only, on the 4045's bitmap mode.
    Laser4045,
    /// Every color a master asks for.  The model is Drongo's own; full
    /// color Interpress printers existed (Pro Illustrator's manual lists
    /// the Versatec 2700 Color Printer).
    #[default]
    TrueColor,
}

impl Model {
    pub const ALL: [Model; 2] = [Model::Laser4045, Model::TrueColor];

    /// As Show Status names the printing option.
    pub fn text(self) -> &'static str {
        match self {
            Model::Laser4045 => "4045 Laser CP",
            Model::TrueColor => "True Color Laser Printer",
        }
    }

    /// Whether it prints in color (its Clearinghouse entry says so).
    pub fn has_color(self) -> bool {
        self.colors() == Colors::Full
    }

    pub fn colors(self) -> Colors {
        match self {
            Model::Laser4045 => Colors::Black,
            Model::TrueColor => Colors::Full,
        }
    }

    /// Whether it prints on such a sheet: the 4045 takes envelopes to
    /// Legal, the made-up color printer every size.
    pub fn takes(self, p: &Paper) -> bool {
        let (w, h) = p.millimeters();
        match self {
            Model::Laser4045 => (98.0..=216.0).contains(&w) && (180.0..=356.0).contains(&h),
            Model::TrueColor => true,
        }
    }

    /// The sizes it offers.
    pub fn papers(self) -> Vec<Paper> {
        Paper::KNOWN.into_iter().filter(|p| self.takes(p)).collect()
    }

    /// How config.db keeps it.
    pub fn code(self) -> &'static str {
        match self {
            Model::Laser4045 => "4045",
            Model::TrueColor => "color",
        }
    }

    pub fn parse(s: &str) -> Option<Model> {
        Model::ALL.into_iter().find(|m| m.code().eq_ignore_ascii_case(s.trim()))
    }
}

/// When a banner page goes before a document (Set Banner).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Banner {
    EveryCopy,
    EverySet,
    Suppressed,
}

impl Banner {
    pub const ALL: [Banner; 3] = [Banner::EveryCopy, Banner::EverySet, Banner::Suppressed];

    pub fn text(self) -> &'static str {
        match self {
            Banner::EveryCopy => "Per copy",
            Banner::EverySet => "Per set of copies",
            Banner::Suppressed => "Suppressed",
        }
    }

    /// As the management API names it.
    pub fn code(self) -> &'static str {
        match self {
            Banner::EveryCopy => "copy",
            Banner::EverySet => "set",
            Banner::Suppressed => "none",
        }
    }

    pub fn parse(s: &str) -> Option<Banner> {
        Banner::ALL.into_iter().find(|b| b.code() == s)
    }
}

/// The printer's power (Shutdown Printer puts it in low power; Wakeup
/// Printer or the next document brings it back).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Full,
    Low,
}
