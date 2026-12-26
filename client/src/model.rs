//! What the server answers (`src/client/api.rs` in Drongo), as types.

use serde::{Deserialize, Serialize};

/// Who is logged on.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Me {
    pub name: String,
    pub domain: String,
    pub organization: String,
    /// The server's own name in the Clearinghouse.
    pub server: String,
    pub administrator: bool,
    /// Those the server has enabled.
    pub services: Vec<Service>,
}

/// A service with pages of its own here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    File,
    Mail,
    Print,
}

impl Me {
    /// `name` as it is short for this person: without the domain where it
    /// is their own, as a workstation shows it.
    pub fn familiar<'a>(&self, name: &'a str) -> &'a str {
        match name.split_once(':') {
            Some((object, rest)) if rest.eq_ignore_ascii_case(&format!("{}:{}", self.domain, self.organization)) => object,
            Some(_) | None => name,
        }
    }
}

impl Me {
    pub fn full(&self) -> String {
        format!("{}:{}:{}", self.name, self.domain, self.organization)
    }
}

/// A folder or a file by where it is: the keys from its volume down.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Place {
    pub volume: String,
    pub path: Vec<String>,
}

impl Place {
    pub fn child(&self, key: &str) -> Place {
        let mut p = self.clone();
        p.path.push(key.to_string());
        p
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Drawer,
    Folder,
    File,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Entry {
    /// What names it in its folder's [`Place`].
    pub key: String,
    pub name: String,
    pub version: u16,
    pub kind: EntryKind,
    #[serde(rename = "type")]
    pub file_type: u32,
    pub size: u64,
    pub modified: i64,
    /// Where a stored desktop's icon stands: the column from the right and the
    /// row from the bottom.
    #[serde(default)]
    pub at: Option<(u16, u16)>,
}

/// What an access list lets the person do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Rights(pub u8);

impl Rights {
    pub const READ: u8 = 1;
    pub const WRITE: u8 = 2;
    pub const OWNER: u8 = 4;
    pub const ADD: u8 = 8;
    pub const REMOVE: u8 = 16;

    pub fn may(self, what: u8) -> bool {
        self.0 & what != 0
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Drawer {
    pub entry: Entry,
    pub owner: String,
    pub pages: u64,
    pub rights: Rights,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub entry: Entry,
    pub created: i64,
    pub created_by: Option<String>,
    pub modified_by: Option<String>,
    pub read: Option<i64>,
    pub read_by: Option<String>,
    pub rights: Rights,
}

/// A piece of a file on its way down.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Part {
    pub name: String,
    pub size: u64,
    pub data: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Summary {
    pub index: u32,
    pub from: String,
    pub subject: String,
    pub posted: i64,
    pub new: bool,
    pub attached: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Letter {
    pub summary: Summary,
    pub to: Vec<String>,
    pub copies: Vec<String>,
    /// Who an answer goes to, when it is not who sent it.
    #[serde(rename = "replyTo")]
    pub reply_to: Vec<String>,
    pub note: String,
    pub size: u64,
    pub attachments: Vec<Attachment>,
}

/// A thing sent with a letter; no name when it is damaged.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Attachment {
    pub part: usize,
    pub name: Option<String>,
    #[serde(rename = "type", default)]
    pub file_type: u32,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub folder: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
    Queued,
    Formatting,
    Completed,
    Warnings,
    Unknown,
    Aborted,
    Canceled,
    Held,
}

impl JobStatus {
    pub fn words(self) -> String {
        match self {
            JobStatus::Queued => t!("job-queued"),
            JobStatus::Formatting => t!("job-formatting"),
            JobStatus::Completed => t!("job-completed"),
            JobStatus::Warnings => t!("job-warnings"),
            JobStatus::Unknown => t!("job-unknown"),
            JobStatus::Aborted => t!("job-aborted"),
            JobStatus::Canceled => t!("job-canceled"),
            JobStatus::Held => t!("job-held"),
        }
    }
}

/// A document on its way through a printer, or done with.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Job {
    pub id: i64,
    pub printer: String,
    pub name: String,
    pub sender: String,
    pub submitted: i64,
    pub finished: i64,
    pub status: JobStatus,
    pub message: String,
    pub pages: u32,
    pub copies: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Jobs {
    pub queue: Vec<Job>,
    pub history: Vec<Job>,
}

/// A printer, and the paper it has.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Printer {
    pub name: String,
    pub papers: Vec<String>,
}

/// What a file is once it is opened.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Opened {
    /// Each page's width and height in points.
    Pages { pages: Vec<(f32, f32)>, prints: bool },
    Text { text: String },
    /// A picture's width and height.
    Picture { picture: (f32, f32) },
    Book { book: Vec<Chapter> },
}

impl Opened {
    /// Whether a printer takes it: of a book, any of its documents.
    pub fn prints(&self) -> bool {
        match self {
            Opened::Pages { prints, .. } => *prints,
            Opened::Book { book } => book.iter().any(|c| c.prints),
            Opened::Text { .. } | Opened::Picture { .. } => false,
        }
    }
}

/// A document of a book; it has no pages if it cannot be shown.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Chapter {
    pub entry: Entry,
    pub pages: Vec<(f32, f32)>,
    pub prints: bool,
}

/// A page's picture: a PNG in base64.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PagePicture {
    pub page: usize,
    pub pages: usize,
    pub png: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    #[default]
    List,
    Icons,
}

/// How files are saved on this computer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    /// Wrapped for PC File Access.
    #[default]
    Pcfa,
    Raw,
}

impl Form {
    pub fn code(self) -> &'static str {
        match self {
            Form::Pcfa => "pcfa",
            Form::Raw => "raw",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Light {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sides {
    #[default]
    One,
    Two,
}

/// A document opened lately.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub place: Place,
    pub name: String,
    #[serde(rename = "type")]
    pub file_type: u32,
    pub opened: i64,
}

/// What a person set for themself; kept by the server, so that it is the
/// same in every browser.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub light: Light,
    /// None follows the system.
    pub language: Option<String>,
    pub two_panes: bool,
    pub view: View,
    pub form: Form,
    /// None is the first.
    pub printer: Option<String>,
    /// None is the document's own.
    pub paper: Option<String>,
    pub sides: Sides,
    pub recent: Vec<Recent>,
}

/// The most documents remembered.
const RECENT: usize = 12;

impl Preferences {
    pub fn opened(&mut self, r: Recent) {
        self.recent.retain(|x| x.place != r.place);
        self.recent.insert(0, r);
        self.recent.truncate(RECENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rights_are_the_servers_own_bits() {
        use drongo::volumes::rights as r;
        assert_eq!([Rights::READ, Rights::WRITE, Rights::OWNER, Rights::ADD, Rights::REMOVE], [r::READ, r::WRITE, r::OWNER, r::ADD, r::REMOVE]);
    }

    #[test]
    fn a_name_is_short_only_in_the_persons_own_domain() {
        let me = Me { name: "Tobias Renn".into(), domain: "Port Averil".into(), organization: "Quillfeather".into(), ..Me::default() };
        assert_eq!(me.familiar("Maud Ekwall:Port Averil:Quillfeather"), "Maud Ekwall");
        assert_eq!(me.familiar("Maud Ekwall:Central:Quillfeather"), "Maud Ekwall:Central:Quillfeather");
        assert_eq!(me.familiar("Maud Ekwall"), "Maud Ekwall");
    }

    #[test]
    fn a_document_opened_again_moves_to_the_front_and_the_list_stays_short() {
        let mut p = Preferences::default();
        let at = |n: i64| Recent { place: Place { volume: "Aqua".into(), path: vec![n.to_string()] }, name: n.to_string(), file_type: 4353, opened: n };
        for n in 0..20 {
            p.opened(at(n));
        }
        p.opened(at(15));
        assert_eq!(p.recent.len(), RECENT);
        assert_eq!(p.recent.iter().take(2).map(|r| r.name.as_str()).collect::<Vec<_>>(), ["15", "19"]);
    }

    #[test]
    fn preferences_an_older_client_kept_are_read() {
        assert_eq!(serde_json::from_value::<Preferences>(serde_json::json!({"two_panes": true, "gone": 1})).unwrap(), Preferences { two_panes: true, ..Default::default() });
    }
}
