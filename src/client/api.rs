//! The web client's calls: JSON-RPC methods over what a [`Client`] can
//! reach.  The table is its own, apart from the management API's, so a
//! person's session never reaches a method made for administrators.
//!
//! A refusal's message is the problem's code ("notAllowed"), never words:
//! the client says it in the person's language.

use super::files::{self, Change, Details, Entry, Files, Kind, Place};
use super::store::{Picture, Refused, Store};
use super::documents::{self, Opened, Which};
use super::{letters, mail, print, Client};
use crate::preview;
use crate::api::methods::{base64, unbase64, Fault, INVALID_PARAMS, MAX_PAYLOAD, NO_METHOD, REFUSED};
use crate::catalog::Service;
use crate::chs::Name;
use crate::pcfa::Item;
use crate::print::Paper;
use crate::print::spooler::{Document, Fineness, NoPreview, Status};
use serde_json::{json, Value};

type Answer = Result<Value, Fault>;

/// The most of a file in one answer; the rest is asked for from there.
const PART: usize = 4 << 20;

fn bad(message: impl Into<String>) -> Fault {
    Fault::new(INVALID_PARAMS, message)
}

fn refused(code: &str) -> Fault {
    Fault::new(REFUSED, code)
}

impl From<files::Problem> for Fault {
    fn from(p: files::Problem) -> Fault {
        use files::Problem as P;
        refused(match p {
            P::NotFound => "notFound",
            P::NotAllowed => "notAllowed",
            P::InUse => "inUse",
            P::NotAFolder => "notAFolder",
            P::NameTaken => "nameTaken",
            P::BadName => "badName",
            P::DrawerFull => "drawerFull",
            P::DiskFull => "diskFull",
            P::IntoItself => "intoItself",
            P::TooLarge => "tooLarge",
            P::Damaged => "damaged",
            P::Failed => "failed",
        })
    }
}

impl From<mail::Problem> for Fault {
    fn from(p: mail::Problem) -> Fault {
        // What was wrong comes after the code, a colon between.
        refused(&match p {
            mail::Problem::NoMailbox => "noMailbox".to_string(),
            mail::Problem::NotFound => "notFound".to_string(),
            mail::Problem::Damaged => "damaged".to_string(),
            mail::Problem::NoService => "noMailService".to_string(),
            mail::Problem::InUse => "mailboxInUse".to_string(),
            mail::Problem::NoRecipient => "noRecipient".to_string(),
            mail::Problem::Unknown(names) => format!("unknownNames:{}", names.join(", ")),
            mail::Problem::Characters(c) => format!("unknownCharacters:{c}"),
            mail::Problem::TooLong => "tooLong".to_string(),
            mail::Problem::Failed => "failed".to_string(),
        })
    }
}

impl From<print::Problem> for Fault {
    fn from(p: print::Problem) -> Fault {
        refused(match p {
            print::Problem::NotFound => "notFound",
            print::Problem::WrongPassword => "wrongPassword",
            print::Problem::TooLate => "tooLate",
            print::Problem::QueueFull => "queueFull",
            print::Problem::Failed => "failed",
        })
    }
}

impl From<documents::Problem> for Fault {
    fn from(p: documents::Problem) -> Fault {
        match p {
            documents::Problem::File(p) => p.into(),
            documents::Problem::Mail(p) => p.into(),
            documents::Problem::Print(p) => p.into(),
            documents::Problem::Preview(p) => refused(match p {
                preview::Problem::UnknownType => "unknownType",
                preview::Problem::Damaged => "damaged",
                preview::Problem::TooLarge => "tooLarge",
                preview::Problem::NoFields => "noFields",
                preview::Problem::NoSuchPage => "notFound",
            }),
        }
    }
}

impl From<Refused> for Fault {
    fn from(r: Refused) -> Fault {
        refused(match r {
            Refused::Name => "badName",
            Refused::Theme => "badTheme",
            Refused::NotAPicture => "notAPicture",
            Refused::PictureTooLarge => "pictureTooLarge",
            Refused::Preferences => "badPreferences",
            Refused::OutOfTurn | Refused::Failed => "failed",
        })
    }
}

/// The most icons drawn in one call.
const MAX_ICONS: usize = 500;

/// For each `{type, name}` the icon with that name in it, for each
/// `{type}` its small picture; null for one that is not installed.
fn icons(c: &Client, p: &Params) -> Result<Value, Fault> {
    let of = p.list("of", |v| Some((u32::try_from(v.get("type")?.as_u64()?).ok()?, v.get("name").and_then(Value::as_str).map(str::to_string))))?;
    if of.len() > MAX_ICONS {
        return Err(bad("\"of\" is too long"));
    }
    Ok(of.iter()
        .map(|(file_type, name)| match name {
            Some(name) => c.icon(*file_type, name).map_or(Value::Null, |i| json!({"ink": base64(&i.ink), "mask": base64(&i.mask)})),
            None => json!(c.small_icon(*file_type)),
        })
        .collect())
}

fn no_preview(p: &NoPreview) -> Fault {
    refused(match p {
        NoPreview::Held => "held",
        NoPreview::NotKept => "notKept",
        NoPreview::Missing => "notFound",
        NoPreview::UnknownFont => "unknownFont",
        NoPreview::Empty(_) => "empty",
        NoPreview::Failed(_) => "failed",
    })
}

/// A call's parameters.
struct Params<'a>(&'a Value);

impl<'a> Params<'a> {
    fn text(&self, key: &str) -> Result<&'a str, Fault> {
        self.0.get(key).and_then(Value::as_str).ok_or_else(|| bad(format!("\"{key}\" (a string) is required")))
    }

    fn number(&self, key: &str) -> Result<u64, Fault> {
        self.0.get(key).and_then(Value::as_u64).ok_or_else(|| bad(format!("\"{key}\" (a whole number) is required")))
    }

    fn fits<T: TryFrom<u64>>(&self, key: &str) -> Result<T, Fault> {
        T::try_from(self.number(key)?).map_err(|_| bad(format!("\"{key}\" is too large")))
    }

    fn list<T>(&self, key: &str, one: impl Fn(&Value) -> Option<T>) -> Result<Vec<T>, Fault> {
        self.0.get(key).and_then(Value::as_array).and_then(|v| v.iter().map(one).collect()).ok_or_else(|| bad(format!("\"{key}\" (a list) is required")))
    }

    fn texts(&self, key: &str) -> Result<Vec<String>, Fault> {
        self.list(key, |v| v.as_str().map(str::to_string))
    }

    fn numbers<T: TryFrom<u64>>(&self, key: &str) -> Result<Vec<T>, Fault> {
        self.list(key, |v| T::try_from(v.as_u64()?).ok())
    }

    fn place(&self, key: &str) -> Result<Place, Fault> {
        let wrong = || bad(format!("\"{key}\" (a volume and a path) is required"));
        let v = self.0.get(key).ok_or_else(wrong)?;
        let volume = v.get("volume").and_then(Value::as_str).ok_or_else(wrong)?;
        let path = v.get("path").and_then(Value::as_array).ok_or_else(wrong)?;
        let path = path.iter().map(|k| k.as_str().map(str::to_string)).collect::<Option<Vec<String>>>().ok_or_else(wrong)?;
        Ok(Place { volume: volume.into(), path })
    }

    /// A file by its place, or an attachment by its letter and part.
    fn which(&self) -> Result<Which, Fault> {
        if self.0.get("place").is_some() { Ok(Which::File(self.place("place")?)) } else { Ok(Which::Attached { letter: self.fits("index")?, part: self.fits("part")? }) }
    }

    fn data(&self) -> Result<Vec<u8>, Fault> {
        let text = self.text("data")?;
        if text.len() > MAX_PAYLOAD.div_ceil(3) * 4 + 4 {
            return Err(files::Problem::TooLarge.into());
        }
        unbase64(text).ok_or_else(|| bad("\"data\" is not base64"))
    }

    fn form(&self) -> Result<Form, Fault> {
        match self.text("form")? {
            "pcfa" => Ok(Form::Pcfa),
            "raw" => Ok(Form::Raw),
            _ => Err(bad("\"form\" is pcfa or raw")),
        }
    }
}

/// How a file is downloaded.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    /// Wrapped for PC File Access, with its name, type, times and folders.
    Pcfa,
    /// Its bytes alone.
    Raw,
}

fn place(p: &Place) -> Value {
    json!({"volume": p.volume, "path": p.path})
}

fn entry(e: &Entry) -> Value {
    let kind = match e.kind {
        Kind::Drawer => "drawer",
        Kind::Folder => "folder",
        Kind::File => "file",
    };
    json!({"key": e.key, "name": e.name, "version": e.version, "kind": kind, "type": e.file_type, "size": e.size, "modified": e.modified, "at": e.at})
}

fn entries(list: &[Entry]) -> Value {
    list.iter().map(entry).collect()
}

fn details(d: &Details) -> Value {
    let by = |n: &Option<Name>| n.as_ref().map(Name::to_string);
    json!({
        "entry": entry(&d.entry), "created": d.created, "createdBy": by(&d.created_by), "modifiedBy": by(&d.modified_by),
        "read": d.read.as_ref().map(|(at, _)| at), "readBy": d.read.as_ref().and_then(|(_, n)| by(n)), "rights": d.rights,
    })
}

fn past_the_end() -> Fault {
    bad("\"at\" is past the end")
}

/// The part of `whole` from the parameter "at" on, no longer than [`PART`].
fn part(p: &Params, name: &str, whole: &[u8]) -> Answer {
    let at: usize = p.fits("at")?;
    let rest = whole.get(at..).ok_or_else(past_the_end)?;
    let data = rest.get(..PART).unwrap_or(rest);
    Ok(json!({"name": name, "size": whole.len(), "data": base64(data)}))
}

fn download(c: &Client, p: &Params, item: &Item) -> Answer {
    let name = letters::file_name(&item.name);
    match p.form()? {
        Form::Pcfa => part(p, &name, &c.wrapped(item)),
        Form::Raw => part(p, &name, &item.data),
    }
}

fn document(d: &Document) -> Value {
    let status = match d.status {
        Status::Pending => "queued",
        Status::InProgress => "formatting",
        Status::Completed => "completed",
        Status::CompletedWithWarning => "warnings",
        Status::Unknown => "unknown",
        Status::Aborted => "aborted",
        Status::Canceled => "canceled",
        Status::Held => "held",
    };
    json!({
        "id": d.id, "printer": d.printer, "name": d.name, "sender": d.sender, "submitted": d.submitted, "finished": d.finished,
        "status": status, "message": d.message, "pages": d.pages, "copies": d.copies,
    })
}

struct Method {
    name: &'static str,
    run: fn(&Client, &Params) -> Answer,
}

const METHODS: &[Method] = &[
    Method { name: "me", run: me },
    Method { name: "preferences.get", run: |c, _| Ok(c.server.web.preferences(&c.user.to_string())) },
    Method { name: "preferences.set", run: |c, p| Ok(c.server.web.set_preferences(&c.user.to_string(), p.0).map(|()| Value::Null)?) },
    Method { name: "files.volumes", run: |c, _| Ok(json!(c.files().volumes())) },
    Method { name: "files.desktop", run: |c, _| Ok(c.files().desktop().as_ref().map_or(Value::Null, place)) },
    Method { name: "files.drawers", run: |c, p| Ok(c.files().drawers(p.text("volume")?)?.iter().map(|d| json!({"entry": entry(&d.entry), "owner": d.owner, "pages": d.pages, "rights": d.rights})).collect()) },
    Method { name: "files.list", run: |c, p| Ok(entries(&c.files().list(&p.place("place")?)?)) },
    Method { name: "files.details", run: |c, p| Ok(details(&c.files().details(&p.place("place")?)?)) },
    Method { name: "files.icons", run: icons },
    Method { name: "files.download", run: download_file },
    Method { name: "files.upload", run: upload },
    Method { name: "files.addFolder", run: |c, p| Ok(entry(&c.files().add_folder(&p.place("place")?, p.text("name")?)?)) },
    Method { name: "files.change", run: change_file },
    Method { name: "files.delete", run: |c, p| done(c.files().delete(&p.place("place")?)) },
    Method { name: "files.copy", run: |c, p| moved(p, |from, into| c.files().copy(from, into)) },
    Method { name: "files.move", run: |c, p| moved(p, |from, into| c.files().relocate(from, into)) },
    Method { name: "mail.inbox", run: |c, _| Ok(c.inbox()?.iter().map(summary).collect()) },
    Method { name: "mail.letter", run: letter },
    Method { name: "mail.attachment", run: |c, p| download(c, p, &c.attachment(p.fits("index")?, p.fits("part")?)?) },
    Method { name: "mail.send", run: send },
    Method { name: "mail.delete", run: |c, p| Ok(c.discard(&p.numbers("indexes")?).map(|()| Value::Null)?) },
    Method { name: "mail.names", run: |c, p| Ok(json!(c.suggest(p.text("part")?))) },
    Method { name: "document.open", run: open_document },
    Method { name: "document.page", run: |c, p| {
        Ok(c.page(&p.which()?, p.fits("page")?, p.0.get("small").and_then(Value::as_bool).unwrap_or(false))?.json())
    } },
    Method { name: "document.text", run: |c, p| Ok(c.document_text(&p.which()?, p.fits("page")?)?.json()) },
    Method { name: "print.printers", run: |c, _| Ok(c.printers()?.iter().map(|p| json!({"name": p.name, "papers": p.papers.iter().map(Paper::code).collect::<Vec<_>>()})).collect()) },
    Method { name: "document.print", run: print_document },
    Method { name: "print.documents", run: documents },
    Method { name: "print.preview", run: preview },
    Method { name: "print.text", run: text },
    Method { name: "print.copy", run: |c, p| part(p, "", &c.printed(p.fits("id")?)?) },
    Method { name: "print.cancel", run: |c, p| Ok(c.cancel(p.fits("id")?).map(|()| Value::Null)?) },
    Method { name: "print.release", run: |c, p| Ok(c.release(p.fits("id")?, p.text("password")?).map(|()| Value::Null)?) },
];

/// Who is logged on, and which of the services behind the client's pages the
/// server has enabled: a stopped one is still enabled.
fn me(c: &Client, _: &Params) -> Answer {
    let services: Vec<&str> = [(Service::File, "file"), (Service::Mail, "mail"), (Service::Print, "print")].into_iter().filter(|(s, _)| c.server.state(*s).is_some()).map(|(_, code)| code).collect();
    Ok(json!({
        "name": c.user().object, "domain": c.user().domain, "organization": c.user().organization,
        "server": c.server.name(), "administrator": c.administers(), "services": services,
    }))
}

fn change_file(c: &Client, p: &Params) -> Answer {
    let given = |key: &str| p.0.get(key).is_some_and(|v| !v.is_null());
    let to = Change {
        name: given("name").then(|| p.text("name").map(str::to_string)).transpose()?,
        version: given("version").then(|| p.fits("version")).transpose()?,
        file_type: given("type").then(|| p.fits("type")).transpose()?,
        created: given("created").then(|| p.fits("created")).transpose()?,
    };
    Ok(entry(&c.files().change(&p.place("place")?, &to)?))
}

fn done(r: files::Result<()>) -> Answer {
    Ok(r.map(|()| Value::Null)?)
}

fn moved(p: &Params, run: impl Fn(&Place, &Place) -> files::Result<Entry>) -> Answer {
    Ok(entry(&run(&p.place("place")?, &p.place("into")?)?))
}

fn download_file(c: &Client, p: &Params) -> Answer {
    let (f, at): (Files, _) = (c.files(), p.place("place")?);
    match p.form()? {
        Form::Pcfa => {
            let item = f.whole(&at)?;
            part(p, &letters::file_name(&item.name), &c.wrapped(&item))
        }
        Form::Raw => {
            let (e, mut source) = f.read(&at)?;
            let (size, mut skip) = (source.len(), p.number("at")?);
            if skip > size {
                return Err(past_the_end());
            }
            let mut piece = |most| source.read_piece(most).map(|(b, _)| b).map_err(|_| refused("failed"));
            while skip > 0 {
                skip -= piece(usize::try_from(skip).unwrap_or(PART).min(PART))?.len() as u64;
            }
            Ok(json!({"name": e.name, "size": size, "data": base64(&piece(PART)?)}))
        }
    }
}

fn upload(c: &Client, p: &Params) -> Answer {
    let (f, at, data) = (c.files(), p.place("place")?, p.data()?);
    let made = match p.form()? {
        Form::Pcfa => f.unwrap(&at, &data)?,
        Form::Raw => {
            let mut up = f.upload(&at)?;
            up.write(&data)?;
            f.store(up, p.text("name")?, p.fits("type")?)?
        }
    };
    Ok(entry(&made))
}

fn open_document(c: &Client, p: &Params) -> Answer {
    Ok(match c.open(&p.which()?)? {
        Opened::File(o) => o.json(),
        Opened::Book(chapters) => json!({"book": chapters.iter().map(|c| json!({"entry": entry(&c.entry), "pages": c.sizes, "prints": c.prints})).collect::<Vec<_>>()}),
    })
}

fn print_document(c: &Client, p: &Params) -> Answer {
    let given = |key: &str| p.0.get(key).is_some_and(|v| !v.is_null());
    let how = print::How {
        printer: p.text("printer")?.into(),
        copies: p.fits("copies")?,
        pages: given("first").then(|| Ok::<_, Fault>((p.fits("first")?, p.fits("last")?))).transpose()?,
        paper: given("paper").then(|| Paper::parse(p.text("paper")?).ok_or_else(|| bad("\"paper\" is no paper's name"))).transpose()?,
        two_sided: given("sides").then(|| p.text("sides").map(|s| s == "two")).transpose()?,
    };
    Ok(json!({"ids": c.print(&p.which()?, p.text("name")?, &how)?}))
}

fn summary(s: &mail::Summary) -> Value {
    json!({"index": s.index, "from": s.from, "subject": s.subject, "posted": s.posted, "new": s.new, "attached": s.attached})
}

fn letter(c: &Client, p: &Params) -> Answer {
    let index = p.fits("index")?;
    let l = c.letter(index)?;
    let attached = |part: &usize| match c.attachment(index, *part) {
        Ok(i) => json!({"part": part, "name": letters::file_name(&i.name), "type": i.file_type, "size": i.data.len(), "folder": i.is_dir}),
        // Shown all the same, so that a damaged one is not passed over.
        Err(_) => json!({"part": part, "name": Value::Null}),
    };
    Ok(json!({"summary": summary(&l.summary), "to": l.to, "copies": l.copies, "replyTo": l.reply_to, "note": l.note, "size": l.size, "attachments": l.attachments.iter().map(attached).collect::<Vec<_>>()}))
}

fn send(c: &Client, p: &Params) -> Answer {
    let forwarded = p.0.get("forwarded").filter(|v| !v.is_null()).map(|v| Ok::<_, Fault>((Params(v).fits("index")?, Params(v).numbers("parts")?))).transpose()?;
    let draft = mail::Draft { to: p.texts("to")?, copies: p.texts("copies")?, subject: p.text("subject")?.into(), note: p.text("note")?.into(), forwarded };
    Ok(c.send(&draft).map(|()| Value::Null)?)
}

fn documents(c: &Client, _: &Params) -> Answer {
    let d = c.documents()?;
    let list = |l: &[Document]| l.iter().map(document).collect::<Vec<_>>();
    Ok(json!({"queue": list(&d.queue), "history": list(&d.history)}))
}

fn preview(c: &Client, p: &Params) -> Answer {
    let v = c.preview(p.fits("id")?, p.fits("page")?, Fineness::asked(p.0.get("fine").and_then(Value::as_bool))).map_err(|e| no_preview(&e))?;
    Ok(json!({"page": v.page, "pages": v.pages, "png": base64(&v.png)}))
}

fn text(c: &Client, p: &Params) -> Answer {
    c.text(p.fits("id")?, p.fits("page")?).map(|t| t.json()).map_err(|e| no_preview(&e))
}

/// What the log on page shows before anyone is logged on: the name, the
/// theme and which pictures there are.
fn appearance(s: &Store, server: &str) -> Value {
    let a = s.appearance();
    let mut v = a.json();
    if a.name.is_empty() {
        v["name"] = json!(Name::parse(server, &Name::default()).object);
    }
    v["logo"] = json!(s.picture_stamp(Picture::Logo));
    v["background"] = json!(s.picture_stamp(Picture::Background));
    v
}

/// The calls answered before anyone is logged on.
pub const OPEN: [&str; 2] = ["appearance", "picture"];

/// Answer one of those.
pub fn open(server: &crate::server::Server, method: &str, params: &Value) -> Answer {
    match method {
        "appearance" => Ok(appearance(&server.web, &server.name())),
        "picture" => {
            let which = Params(params).text("which").map(Picture::parse)?.ok_or_else(|| bad("\"which\" is logo or background"))?;
            Ok(server.web.picture(which).map_or(Value::Null, |b| json!(base64(&b))))
        }
        _ => Err(Fault::new(NO_METHOD, format!("no method \"{method}\""))),
    }
}

/// Answer one of the client's calls.
pub fn dispatch(c: &Client, method: &str, params: &Value) -> Answer {
    let m = METHODS.iter().find(|m| m.name == method).ok_or_else(|| Fault::new(NO_METHOD, format!("no method \"{method}\"")))?;
    (m.run)(c, &Params(params))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{client, server, VOLUME};
    use super::*;

    fn call(c: &Client, method: &str, params: Value) -> Result<Value, String> {
        dispatch(c, method, &params).map_err(|f| f.message)
    }

    #[test]
    fn a_file_goes_up_and_comes_down_in_both_forms_and_only_for_who_may() {
        let s = server("api-files");
        let (tom, huck) = (client(&s, "Tom"), client(&s, "Huck"));
        let fence = json!({"volume": VOLUME, "path": ["Fence"]});
        let up = json!({"place": fence, "form": "raw", "name": "Memo", "type": 2, "data": base64(b"whitewash")});
        let key = call(&tom, "files.upload", up.clone()).unwrap()["key"].clone();
        assert_eq!(call(&huck, "files.upload", up).unwrap_err(), "notAllowed");
        let memo = json!({"volume": VOLUME, "path": ["Fence", key]});
        let down = |c: &Client, form: &str, at: u64| call(c, "files.download", json!({"place": memo, "form": form, "at": at}));
        assert_eq!(down(&tom, "raw", 5).unwrap(), json!({"name": "Memo", "size": 9, "data": base64(b"wash")}));
        assert_eq!(down(&huck, "raw", 0).unwrap_err(), "notAllowed");
        assert_eq!(down(&huck, "pcfa", 0).unwrap_err(), "notAllowed");
        assert!(down(&tom, "raw", 10).is_err());
        let wrapped = down(&tom, "pcfa", 0).unwrap();
        let again = call(&tom, "files.upload", json!({"place": fence, "form": "pcfa", "data": wrapped["data"]})).unwrap();
        assert_eq!((again["name"].as_str(), again["version"].as_u64(), again["size"].as_u64()), (Some("Memo"), Some(2), Some(9)));
    }

    #[test]
    fn preferences_are_kept_for_each_person_apart() {
        let s = server("api-preferences");
        let (tom, becky) = (client(&s, "Tom"), client(&s, "Becky"));
        call(&tom, "preferences.set", json!({"panes": 2})).unwrap();
        assert_eq!(call(&tom, "preferences.get", Value::Null).unwrap(), json!({"panes": 2}));
        assert_eq!(call(&becky, "preferences.get", Value::Null).unwrap(), Value::Null);
        assert!(call(&tom, "preferences.set", json!({"x": "y".repeat(40_000)})).is_err());
    }

    #[test]
    fn a_person_is_told_the_enabled_services_also_while_one_is_stopped() {
        let s = server("api-services");
        let tom = client(&s, "Tom");
        for v in [Service::File, Service::Mail, Service::Print] {
            s.disable_service(v).unwrap();
        }
        assert_eq!(call(&tom, "me", Value::Null).unwrap()["services"], json!([]));
        s.enable_service(Service::Print).unwrap();
        s.enable_service(Service::File).unwrap();
        assert_eq!(call(&tom, "me", Value::Null).unwrap()["services"], json!(["file", "print"]));
        s.stop_service(Service::Print).unwrap();
        assert_eq!(call(&tom, "me", Value::Null).unwrap()["services"], json!(["file", "print"]));
    }

    #[test]
    fn a_management_method_is_not_there_for_a_person() {
        let s = server("api-table");
        let ann = client(&s, "Ann");
        for m in ["server.info", "fs.browse", "chs.user.add", "profile.set"] {
            assert_eq!(dispatch(&ann, m, &Value::Null).unwrap_err().code, NO_METHOD, "{m}");
        }
        assert_eq!(call(&ann, "me", Value::Null).unwrap()["administrator"], json!(true));
        assert_eq!(call(&client(&s, "Tom"), "mail.inbox", Value::Null).unwrap_err(), "noMailbox");
    }
}
