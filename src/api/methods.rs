//! The management API's methods: everything the Executive can see and
//! change, as JSON.  Each method names the scope it needs.

use super::caller::{Caller, Person, Scope};
use crate::catalog::Service;
use crate::chs::workstation::{Workaround, Workstation};
use crate::time::ClockOffset;
use crate::chs::{self, property, Name};
use crate::exec::format;
use crate::prefix::profile::{self, format_processor, Kind};
use crate::server::{Refused, Run, Server};
use crate::volumes::Added;
use crate::web::sessions::Session;
use serde_json::{json, Map, Value};
use std::sync::Arc;

mod addresses;
mod adobe;
mod backups;
mod cms;
mod databases;
mod files;
mod gws;
mod internet;
mod its;
mod librarian;
mod lists;
pub(crate) mod more;
mod pcfs;
mod print;
mod rbs;
mod sms;
pub(super) mod told;
mod web_client;
pub use more::{base64, unbase64, API_VERSION, MAX_PAYLOAD};

/// A JSON-RPC error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub code: i64,
    pub message: String,
}

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const NO_METHOD: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
/// The caller may not call the method.
pub const FORBIDDEN: i64 = -32003;
/// The server refused or failed what was asked.
pub const REFUSED: i64 = -32000;

impl Fault {
    pub fn new(code: i64, message: impl Into<String>) -> Fault {
        Fault { code, message: message.into() }
    }
}

fn bad(message: impl Into<String>) -> Fault {
    Fault::new(INVALID_PARAMS, message)
}

fn refused(message: impl Into<String>) -> Fault {
    Fault::new(REFUSED, message)
}

/// One call: the server, who calls and with what.
pub struct Call<'a> {
    pub server: &'a Arc<Server>,
    pub caller: &'a Caller,
    pub params: &'a Value,
}

impl Call<'_> {
    fn text(&self, key: &str) -> Result<&str, Fault> {
        self.params.get(key).and_then(Value::as_str).ok_or_else(|| bad(format!("\"{key}\" (a string) is required")))
    }

    fn text_or<'b>(&'b self, key: &str, default: &'b str) -> Result<&'b str, Fault> {
        match self.params.get(key) {
            None | Some(Value::Null) => Ok(default),
            Some(v) => v.as_str().ok_or_else(|| bad(format!("\"{key}\" must be a string"))),
        }
    }

    fn number(&self, key: &str) -> Result<Option<u64>, Fault> {
        match self.params.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_u64().map(Some).ok_or_else(|| bad(format!("\"{key}\" must be a whole number"))),
        }
    }

    fn flag(&self, key: &str) -> Result<Option<bool>, Fault> {
        match self.params.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v.as_bool().map(Some).ok_or_else(|| bad(format!("\"{key}\" must be true or false"))),
        }
    }

    fn service(&self) -> Result<Service, Fault> {
        let v = self.text("service")?;
        named_service(v).ok_or_else(|| bad(format!("no service \"{v}\"")))
    }

    /// A Clearinghouse name from a parameter, completed with the server's
    /// domain and organization.
    fn name(&self, key: &str) -> Result<Name, Fault> {
        let v = self.text(key)?;
        if v.trim().is_empty() {
            return Err(bad(format!("\"{key}\" is empty")));
        }
        Ok(Name::parse(&self.server.qualify(v), &Name::default()))
    }

    /// A processor number, in any form it is typed in; None when it is
    /// left out, null or blank.
    fn processor(&self) -> Result<Option<[u8; 6]>, Fault> {
        match self.text_or("processor", "")?.trim() {
            "" => Ok(None),
            text => profile::parse_processor(text).map(Some).ok_or_else(|| bad("That is not a processor number.")),
        }
    }

    fn property(&self) -> Result<u32, Fault> {
        self.number("property")?.and_then(|p| u32::try_from(p).ok()).ok_or_else(|| bad("\"property\" (a Clearinghouse property number) is required"))
    }
}

pub struct Method {
    pub name: &'static str,
    pub scope: Scope,
    /// What the server log says of its calls.
    pub told: told::Told,
    pub summary: &'static str,
    pub run: fn(&Call) -> Result<Value, Fault>,
}

/// A method that changes nothing: its calls are not logged.
const fn m(name: &'static str, scope: Scope, summary: &'static str, run: fn(&Call) -> Result<Value, Fault>) -> Method {
    Method { name, scope, told: told::Told::Nothing, summary, run }
}

/// A method that changes something: the log says the caller did `what`.
const fn did(name: &'static str, scope: Scope, verb: told::Verb, what: &'static str, summary: &'static str, run: fn(&Call) -> Result<Value, Fault>) -> Method {
    Method { name, scope, told: told::Told::Did(verb, what), summary, run }
}

/// A method that changes something which what carries it out logs.
const fn by_service(name: &'static str, scope: Scope, summary: &'static str, run: fn(&Call) -> Result<Value, Fault>) -> Method {
    Method { name, scope, told: told::Told::ByService, summary, run }
}

pub static METHODS: &[Method] = &[
    m("system.methods", Scope::Read, "The methods, with the scope each needs.", methods),
    m("system.whoami", Scope::Read, "The caller's name and scope.", whoami),
    m("server.info", Scope::Read, "The server's name, numbers, network and uptime.", server_info),
    m("server.log", Scope::Read, "Server log lines, newest last {limit, before}, with whether each says something failed, or, for a live tail, the lines after an id {after}.", server_log),
    m("genesis.status", Scope::Read, "Whether genesis has set the prefix up {done, server}.", more::genesis_status),
    m("genesis.parseNetwork", Scope::Read, "A network number as typed {text} → {network, text}.", more::genesis_parse_network),
    by_service("genesis.run", Scope::Admin, "Set up a new prefix; refused once it is set up.", more::genesis_run),
    m("system.version", Scope::Read, "Drongo's version and the API's {drongo, api}.", more::system_version),
    m("server.metrics", Scope::Read, "Counters for every service, grouped by service.", more::server_metrics),
    m("server.sessions", Scope::Read, "Open File Service, Mail Service and Executive sessions.", more::server_sessions),
    m("server.executives", Scope::Read, "The Executives open on the server.", executives),
    m("server.stations", Scope::Read, "Stations on the server's hosted NetHub: what each speaks, its processor number or Pup address, its registered name, and its last boot request.", stations),
    did("server.stop", Scope::Admin, told::STOP, "the server", "Stop the server and end every session on it, as the Executive's Stop Server.", server_stop),
    m("services.list", Scope::Read, "Every service: active, run, started.", services_list),
    did("services.run", Scope::Operate, told::RUN, "{service}", "Run a service {service}.", services_run),
    did("services.start", Scope::Operate, told::START, "{service}", "Start a run service {service}.", services_start),
    did("services.stop", Scope::Operate, told::STOP, "{service}", "Stop a run service {service}.", services_stop),
    did("services.activate", Scope::Admin, told::ADD, "{service} to the active list", "Put a service on the active list {service}.", services_activate),
    did("services.deactivate", Scope::Admin, told::REMOVE, "{service} from the active list", "Take a service off the active list {service}.", services_deactivate),
    did("services.enable", Scope::Admin, told::ENABLE, "{service}", "Turn a service on {service}: activate, run and start it.", services_enable),
    did("services.disable", Scope::Admin, told::DISABLE, "{service}", "Turn a service off {service}: stop it, close its context and deactivate it.", services_disable),
    m("services.addresses", Scope::Read, "Where a service people reach over HTTP or Telnet answers {service} -> [{entry, addresses: [{address, at (where it is reached), error (why it is not); neither while it is stopped}]}].", addresses::list),
    did("services.addresses.set", Scope::Admin, told::MOVE, "{service} to {addresses}", "Move a service people reach over HTTP or Telnet {service, entry? (Addresses), addresses: [host:port]}: at once, if every address can be had, else nothing changes.", addresses::set),
    m("network.adapters", Scope::Read, "The Ethernet adapters of the server's computer it can be on [{name (for the profile), label}]; the error says why there are none.", more::network_adapters),
    m("profile.get", Scope::Read, "Profile entries {section?}.", profile_get),
    m("databases.status", Scope::Read, "What is wrong with the server's own databases, for an alarm: {damaged: [{title, path, copy: when the last good copy was made, waits: whether it is put back when the server next starts}], unsaved: null, or why no backup can be made and when the last was {why, last}, mended: [{title, path, copy}], those found damaged when the server started and put back}.", databases::status),
    did("databases.restore", Scope::Admin, told::SCHEDULE, "the restore of {database}", "Put the last good copy of a database back when the server next starts {database (its path)}.", databases::restore),
    did("profile.set", Scope::Admin, told::SET, "{section} {entry}[ to {value}]", "Change a profile entry {section, entry, value}.", profile_set),
    m("chs.domains", Scope::Read, "Every organization and domain, with how many objects each holds and the servers that keep it, {organization, domain, objects, servers: [{name, up}]}.", lists::chs_domains),
    m("chs.search", Scope::Read, "Objects in every domain, or one, a page at a time {text? (part of a name or alias), organization?, domain?, kinds? ([\"User\", …], every one when left out), order? (name, domain, organization, kind), descending?, offset?, limit? (100)} → {total, kinds: [{kind, count}], objects}.", lists::chs_search),
    m("chs.reach", Scope::Read, "The groups a name is in and the file drawers it can reach, with its rights and through which member {name}.", lists::chs_reach),
    did("chs.domain.add", Scope::Admin, told::ADD, "domain {domain}", "Add a domain {domain: \"domain:organization\"}: a new one, or a copy of one other servers keep.", more::chs_domain_add),
    did("chs.domain.delete", Scope::Admin, told::DELETE, "domain {domain}", "Delete this server's copy of a domain {domain}; with the last copy go its objects.", more::chs_domain_delete),
    by_service("chs.join", Scope::Admin, "Join the other servers of this server's network {name, password}, an administrator's there -> {server}, the one that let it in.", more::chs_join),
    m("chs.objects", Scope::Read, "Object names matching {pattern?, property?}; with detail: true, each with its property numbers.", chs_objects),
    m("chs.object", Scope::Read, "An object's aliases and properties {name}.", chs_object),
    did("chs.create", Scope::Admin, told::CREATE, "{name}", "Create an object {name}.", chs_create),
    did("chs.delete", Scope::Admin, told::DELETE, "{name}", "Delete an object {name}.", chs_delete),
    did("chs.alias.add", Scope::Admin, told::ADD, "alias {alias} for {name}", "Add an alias {alias, name}.", chs_alias_add),
    did("chs.alias.delete", Scope::Admin, told::DELETE, "alias {alias}", "Delete an alias {alias}.", chs_alias_delete),
    did("chs.item.set", Scope::Admin, told::CHANGE, "property {property} of {name}", "Set an item property {name, property, text | words}.", chs_item_set),
    did("chs.property.delete", Scope::Admin, told::DELETE, "property {property} of {name}", "Delete a property {name, property}.", chs_property_delete),
    did("chs.member.add", Scope::Admin, told::ADD, "member {member} to {name}", "Add a group member {name, property, member}.", chs_member_add),
    did("chs.member.delete", Scope::Admin, told::DELETE, "member {member} from {name}", "Delete a group member {name, property, member}.", chs_member_delete),
    did("chs.password.set", Scope::Admin, told::CHANGE, "the password of {name}", "Set a user's password (simple and strong keys) {name, password}.", chs_password_set),
    did("chs.user.add", Scope::Admin, told::ADD, "user {name}", "Add a user as Add User does {name, password, fileService?, description?, aliases?}.", chs_user_add),
    did("chs.group.add", Scope::Admin, told::ADD, "group {name}", "Add a group as Add Group does {name, description?}.", chs_group_add),
    did("chs.workstation.add", Scope::Admin, told::ADD, "workstation {name}", "Add a workstation as Add Workstation does {name, description?, processor?}.", chs_workstation_add),
    did("chs.printService.add", Scope::Admin, told::ADD, "print service {name}", "Register a print service that cannot register itself {name, description?, network, processor}.", chs_print_service_add),
    did("chs.description.set", Scope::Admin, told::CHANGE, "the description of {name}", "Change an object's description {name, description}.", chs_description_set),
    did("chs.home.set", Scope::Admin, told::CHANGE, "the home File Service of {name}[ to {fileService}]", "Change a user's home File Service {name, fileService?}; none clears it.", chs_home_set),
    m("fs.volumes", Scope::Read, "File Service volumes: state, description, how many drawers, and the drawers at least half way to their page limits.", lists::fs_volumes),
    m("fs.drawers", Scope::Read, "A volume's drawers {volume}: owner, pages, how many access list entries and the rights of everyone.", lists::fs_drawers),
    m("fs.drawer", Scope::Read, "One drawer with its access list {volume, drawer}.", lists::fs_drawer),
    m("fs.access", Scope::Read, "Access list entries on every volume, a page at a time {member? (part of a name) | everyone?, rights? (bits), volume?, offset?, limit? (100)} → {total, entries}.", lists::fs_access),
    did("fs.volume.create", Scope::Admin, told::CREATE, "volume {name}", "Create a volume {name}.", fs_volume_create),
    did("fs.volume.state", Scope::Admin, told::SET, "volume {name} {state}", "Set a volume closed, open or online {name, state}.", fs_volume_state),
    did("fs.drawer.add", Scope::Admin, told::ADD, "drawer {name} on {volume}", "Add a file drawer {volume, name, owner, pageLimit?, path?}; with path, the drawer serves that host folder in place.", fs_drawer_add),
    did("fs.drawer.delete", Scope::Admin, told::DELETE, "drawer {name} on {volume}", "Delete a file drawer {volume, name}.", fs_drawer_delete),
    did("fs.volume.delete", Scope::Admin, told::DELETE, "volume {name}", "Delete a volume that is not online {name, force?}.", more::fs_volume_delete),
    did("fs.drawer.set", Scope::Admin, told::CHANGE, "drawer {drawer} on {volume}", "Change a file drawer {volume, drawer, name?, owner?, pageLimit?}.", more::fs_drawer_set),
    did("fs.drawer.access.set", Scope::Admin, told::CHANGE, "the access of {member} to {drawer} on {volume}[ to {rights}]", "Set a member's rights on a drawer {volume, drawer, member, rights: [read, write, add, remove, owner]}.", more::fs_drawer_access_set),
    m("fs.browse", Scope::Read, "Files in a volume's drawer {volume, path?, incomplete?}, with their attributes; a path is names joined by /, the newest version of each unless it ends in !N, or an array of the keys given here; with incomplete, also those only partly copied from floppies, as {incomplete: {number, runs, pages, lastPart}}.", more::fs_browse),
    m("fs.file.get", Scope::Read, "A file's content, or a file or folder as a PC File Access file {volume, path, format?: raw|pcfa, incomplete? (its number)} → {name, version, format, createdOn?, modifiedOn?, data (base64)}.", files::fs_file_get),
    m("fs.file.preview", Scope::Read, "Open a file to look at: one of a volume {volume, path}, a book or a stack of cards as all it holds, or one that is sent {data (base64)} → {id, and pages: [[width, height]] in points and prints, picture: [width, height] in pixels, or text}.", files::fs_file_preview),
    m("fs.preview.page", Scope::Read, "A page of a file open to look at {id, page (from 1), small?} → {page, pages, png (base64; a picture that is a JPEG as it is)}.", files::fs_preview_page),
    m("fs.preview.text", Scope::Read, "What the pages of a file open to look at say, from a page on and as many as fit in an answer {id, page? (from 1)} → {pages: [[width, height]], texts: [[{at, toward, size, text, ends}]]}; in points from the page's top left corner, ends being how far along the baseline each character ends.", files::fs_preview_text),
    did("fs.file.put", Scope::Admin, told::STORE, "{name} in {path} on {volume}", "Store a file in a drawer or folder {volume, path, data (base64), format?: raw|pcfa|parts, name?, type?, version?, createdOn?, modifiedOn?, createdBy?} → {name, version, items, size}, or {name, incomplete} while parts are missing.", files::fs_file_put),
    did("fs.file.attributes.set", Scope::Admin, told::CHANGE, "the attributes of {path} on {volume}", "Change a file's name, version, type or times {volume, path, name?, version?, type?, createdOn?, modifiedOn?}.", files::fs_file_attributes_set),
    did("fs.file.delete", Scope::Admin, told::DELETE, "{path} on {volume}", "Delete a file, or a folder and everything in it {volume, path, incomplete?}.", files::fs_file_delete),
    did("fs.file.move", Scope::Admin, told::MOVE, "{path} on {volume} to {toPath}[ on {toVolume}]", "Move a file or folder to another folder or drawer {volume, path, toVolume?, toPath} -> {name, version}.", files::fs_file_move),
    did("fs.file.copy", Scope::Admin, told::COPY, "{path} on {volume} to {toPath}[ on {toVolume}]", "Copy a file or folder, with every attribute, to another folder or drawer {volume, path, toVolume?, toPath} -> {name, version}.", files::fs_file_copy),
    did("fs.folder.add", Scope::Admin, told::CREATE, "folder {name} in {path} on {volume}", "Make a folder in a drawer or folder {volume, path, name, reuse? (take the one of that name there)}.", files::fs_folder_add),
    m("fs.backup.list", Scope::Read, "The File Service's backup schedules, backups made, what is running, how the last restore went and how far the mirror of the PARC archive is.", backups::fs_backup_list),
    did("fs.backup.start", Scope::Admin, told::START, "a backup of [{drawer} on ]{volume}", "Back up a volume, or one file drawer, to an archive on the server {volume, drawer?, path (.tar.gz; {date} is the day), full}; without full, only what changed.", backups::fs_backup_start),
    did("fs.backup.stop", Scope::Admin, told::STOP, "the backup or restore of {volume}", "Stop the backup or restore of a volume {volume}.", backups::fs_backup_stop),
    did("fs.backup.schedule.set", Scope::Admin, told::CHANGE, "the backup schedule of [{drawer} on ]{volume}", "Back a volume or file drawer up on a schedule {volume, drawer?, path, cycle (days in which every file goes again; 0: every time), hours, start?, stop?, automatic?}, or change what is given of one.", backups::fs_backup_schedule_set),
    did("fs.backup.schedule.delete", Scope::Admin, told::DELETE, "the backup schedule of [{drawer} on ]{volume}", "Delete a backup schedule {volume, drawer?}.", backups::fs_backup_schedule_delete),
    did("fs.backup.schedule.run", Scope::Admin, told::START, "the scheduled backup of [{drawer} on ]{volume}", "Run a scheduled backup now {volume, drawer?}.", backups::fs_backup_schedule_run),
    did("fs.backup.increment.delete", Scope::Admin, told::DELETE, "backup {id}", "Delete a backup and its archive {id}.", backups::fs_backup_increment_delete),
    m("fs.backup.inspect", Scope::Read, "What a backup holds {path | id}, how many backups before it are restored with it, and which of those are missing.", backups::fs_backup_inspect),
    did("fs.restore", Scope::Admin, told::START, "a restore of [{container} on ]{volume}", "Restore a backup onto a volume {path | id, volume, container? (drawer/folder/file), existing: newer | overwrite | version}.", backups::fs_restore),
    did("fs.mirror.start", Scope::Admin, told::START, "a mirror of {paths} from the PARC archive[ to {volume}]", "Download files of the PARC archive and restore them {paths (such as [IO]<Murray>, separated by commas; * is everything), volume? (without it, the volumes named as PARC's, created if missing), existing: newer | overwrite | version} -> {id}.", backups::fs_mirror_start),
    did("fs.mirror.stop", Scope::Admin, told::CANCEL, "the mirror from the PARC archive", "Cancel the mirror of the PARC archive and delete what it downloaded; files restored already stay.", backups::fs_mirror_stop),
    m("print.printers", Scope::Read, "Printers: their state, queue, settings, and the papers and substitution fonts each can have.", print::printers),
    m("print.jobs", Scope::Read, "A printer's documents {printer, done?}.", print::jobs),
    did("print.cancel", Scope::Operate, told::CANCEL, "[document {id}][every document waiting for {printer}]", "Cancel a document {id}, or every one waiting {printer}.", print::cancel),
    did("print.job.delete", Scope::Operate, told::DELETE, "[document {id}][every finished document of {printer}]", "Take a finished document and its printed copy out of the history {id}, or every one {printer}.", print::job_delete),
    did("print.job.priority", Scope::Operate, told::CHANGE, "the priority of document {id} to {priority}", "Change a waiting document's priority {id, priority (SALow, Low, Normal, High, SAHigh)}.", print::job_priority),
    did("print.job.release", Scope::Operate, told::RELEASE, "document {id}", "Release a held document {id, password}.", print::job_release),
    did("print.printer.set", Scope::Operate, told::CHANGE, "printer {name}", "Change a printer; what is left out stays {name, queuing? (start, stop), printing? (start, stop, stopNow: the document in hand goes back in the queue), reason?, paper?, papers? (the others it holds), substitution?, banner? (copy: for every copy, set: for every set of copies, none), bannerDetail? (terse, verbose), bannerMaster? (a file of the BP folder, or empty), bannerPaper? (empty: the document's), errorPage? (terse, verbose, none), errorPaper?, plex? (simplex, duplex, tumble), onRun? (start, wait), model? (4045, color), power? (full, low)}. A paper is a name or width x length in millimeters.", print::printer_set),
    did("print.printer.rename", Scope::Admin, told::RENAME, "printer {name} to {newName}", "Rename a printer while the Print Service is stopped, its description kept {name, newName}.", print::printer_rename),
    did("print.printer.directory", Scope::Admin, told::CHANGE, "the directory of printer {name}[ to {path}]", "Where a printer looks for files it lacks {name, path? (a File Service directory; empty: nowhere), user?, password? (left out: the one it has)}.", print::printer_directory),
    did("print.printer.target", Scope::Admin, told::CHANGE, "the target of printer {name}[ to {target}]", "Make a printer send its documents to another Print Service {name, target (a Clearinghouse name or network address; empty: print them itself)} -> {reached}.", print::printer_target),
    did("print.printer.diagnostic", Scope::Operate, told::TEST, "printer {name}", "Test a printer's interface {name}.", print::printer_diagnostic),
    did("print.printer.add", Scope::Admin, told::ADD, "printer {name}", "Add a printer {name}.", print::printer_add),
    did("print.printer.delete", Scope::Admin, told::DELETE, "printer {name}", "Delete a printer and its spool {name}.", print::printer_delete),
    m("print.statistics", Scope::Read, "A printer's counts since the last reset, since the server started and in all {printer}.", print::statistics),
    did("print.statistics.reset", Scope::Operate, told::RESET, "the statistics of printer {printer}", "Set a printer's counts back to zero, the totals kept {printer}.", print::statistics_reset),
    m("print.files", Scope::Read, "The files in a printer's folder {printer, folder (BP, FNT, FRM, IMG, LIB, LGO, SEQ, SPL, TP, XCS)}; encrypted is true of a font whose characters are.", print::files),
    did("print.file.add", Scope::Admin, told::ADD, "{name} to {folder} of printer {printer}", "Put a file in a printer's folder, raw or NSInterop-wrapped {printer, folder, name, data (base64)} -> {name it has there}.", print::file_add),
    did("print.file.delete", Scope::Admin, told::DELETE, "{name} from {folder} of printer {printer}", "Delete a file from a printer's folder {printer, folder, name}.", print::file_delete),
    did("print.testPattern", Scope::Operate, told::PRINT, "test pattern {name} on {printer}", "Print a test pattern {printer, name (a file of the TP folder), copies? (1 to 100)} -> {id}.", print::test_pattern),
    m("print.document.preview", Scope::Read, "A picture of a document's page, waiting or printed {id, page? (from 1), fine? (every dot of the printer's)} -> {page, pages, png (base64)}.", print::document_preview),
    m("print.document.text", Scope::Read, "What a document's pages say, waiting or printed, from a page on and as many as fit in an answer {id, page? (from 1)} -> {pages: [[width, height]], texts: [[{at, toward, size, text, ends}]]}; in points from the sheet's top left corner, ends being how far along the baseline each character ends.", print::document_text),
    m("print.file.preview", Scope::Read, "A picture of a file in a printer's folder: its page, a form, logo or image filling the sheet, or a sheet of a font's characters {printer, folder, name, page?, width?, height? (of a font's sheet, in points)} -> {page, pages, png (base64)}.", print::file_preview),
    m("print.document.pdf", Scope::Read, "A printed document as PDF {id}; pdf is base64.", print::document_pdf),
    m("mail.mailboxes", Scope::Read, "Mailboxes and how many messages each holds.", mail_mailboxes),
    did("mail.mailbox.add", Scope::Admin, told::ADD, "mailbox {name}", "Add a mailbox {name}.", mail_mailbox_add),
    did("mail.mailbox.delete", Scope::Admin, told::DELETE, "mailbox {name}", "Delete a mailbox and its messages {name}.", mail_mailbox_delete),
    m("mail.internet", Scope::Admin, "Whether internet mail is allowed, the linked accounts, and how many recipients wait {allowed, accounts, waiting}.", internet::status),
    did("mail.internet.allow", Scope::Admin, told::TURN, "internet mail {allowed}", "Allow internet mail or not {allowed}.", internet::allow),
    did("mail.internet.link", Scope::Admin, told::LINK, "{address} to mailbox {mailbox}", "Try an internet account and link it to a mailbox {mailbox, address, password, login?, read?, send?, days?}.", internet::link),
    did("mail.internet.unlink", Scope::Admin, told::UNLINK, "the internet account of {mailbox}", "Unlink a mailbox's internet account {mailbox}.", internet::unlink),
    m("mail.messages", Scope::Read, "A mailbox's message envelopes {mailbox}.", more::mail_messages),
    m("webClient.status", Scope::Read, "How the web client looks {name (shown in place of the server's), theme (default, gray, teal, green, plum, brick, or {light, dark}: {bar, background, accent, icons}), logo, background (stamps that change with the pictures, or null)}.", web_client::status),
    did("webClient.appearance.set", Scope::Admin, told::CHANGE, "the appearance of the web client", "Set the name and the colors everyone sees in the web client {name?, theme?}; one left out goes back to the server's own.", web_client::appearance_set),
    m("webClient.picture", Scope::Read, "The web client's logo or the picture behind its home page {which: logo | background} -> {data (base64) or null}.", web_client::picture),
    did("webClient.picture.set", Scope::Admin, told::CHANGE, "the web client's {which}", "Set the web client's logo or background, a PNG or JPEG picture {which: logo | background, data (base64), or null for none}.", web_client::picture_set),
    m("webClient.fonts", Scope::Read, "The screen fonts and hyphenation dictionaries documents are drawn with in the web client, and the icons of its files -> {installed: [{name, families, script (Latin, Arabic, Hebrew, Chinese, Kana, Kanji; none for tables of points and accents), sizes, styles, borrowed | language | icons (how many), bytes, added}], missing: [{family, size, style}]}; missing are those a document asked for since the fonts last changed.", web_client::fonts),
    m("webClient.sessions", Scope::Read, "Who is logged on to the web client, in a browser or with its program, from where and since when.", web_client::sessions),
    did("webClient.session.end", Scope::Admin, told::LOG_OFF, "{name} from the web client", "Log somebody off the web client {id} -> {name}.", web_client::session_end),
    did("webClient.font.add", Scope::Admin, told::INSTALL, "web client fonts: {fonts} fonts, {dictionaries} dictionaries, {icons} icons", "Install every screen font, dictionary and icon in a file: one of them, or a floppy, disc or archive they shipped on {data (base64), at?, size? (of the whole, when it comes in parts, each after the one before)} -> {fonts, dictionaries, icons, known}, or null while parts are missing.", web_client::font_add),
    did("webClient.font.delete", Scope::Admin, told::DELETE, "web client font {name}", "Delete a screen font, a dictionary or a file of icons {name}.", web_client::font_delete),
    m("ecs.ports", Scope::Read, "RS-232-C ports with their statistics.", ecs_ports),
    did("ecs.port.put", Scope::Admin, told::CHANGE, "port {port.name}", "Add or change a port {port, was?}.", ecs_port_put),
    did("ecs.port.hostKey.forget", Scope::Admin, told::REMOVE, "the SSH host's key of port {name}", "Forget the key a port's SSH host is known by, so that the next one it shows is taken {name}.", ecs_port_forget_host_key),
    did("ecs.port.delete", Scope::Admin, told::DELETE, "port {name}", "Delete a port {name}.", ecs_port_delete),
    m("ecs.tcp", Scope::Read, "The TCP-IP Services entry {name, description}, or null.", ecs_tcp),
    did("ecs.tcp.put", Scope::Admin, told::CHANGE, "TCP-IP Services {name}", "Set the TCP-IP Services entry {name, description}.", ecs_tcp_put),
    did("ecs.tcp.delete", Scope::Admin, told::DELETE, "TCP-IP Services", "Delete the TCP-IP Services entry.", ecs_tcp_delete),
    m("ecs.hosts", Scope::Read, "The emulated hosts of every family, with their controllers, default ports and whether the service runs.", ecs_hosts),
    did("ecs.host.put", Scope::Admin, told::CHANGE, "emulated host {host.name}", "Add or change an emulated host {host, was?}.", ecs_host_put),
    did("ecs.host.delete", Scope::Admin, told::DELETE, "emulated host {name}", "Delete an emulated host {name}.", ecs_host_delete),
    did("ecs.host.default", Scope::Admin, told::CHANGE, "default host of {port}", "Assign a port's default host for a family {port, host, family?}.", ecs_host_default),
    m("irs.circuits", Scope::Read, "Internetwork Routing Service circuits, their state and traffic.", irs_circuits),
    m("irs.routes", Scope::Read, "Networks reached through circuits.", irs_routes),
    did("irs.circuit.put", Scope::Admin, told::CHANGE, "circuit {circuit.description}", "Add or change a stopped circuit {circuit: {id?, description, kind, autostart, speed, fullDuplex, line, phones, clusternet}}.", irs_circuit_put),
    did("irs.circuit.delete", Scope::Admin, told::DELETE, "circuit {id}", "Delete a stopped circuit {id}.", irs_circuit_delete),
    did("irs.circuit.start", Scope::Operate, told::START, "circuit {id}", "Start a circuit {id}.", irs_circuit_start),
    did("irs.circuit.stop", Scope::Operate, told::STOP, "circuit {id}", "Stop a circuit {id}.", irs_circuit_stop),
    m("boot.files", Scope::Read, "Boot mappings from the profile, resolved against the File Service.", boot_files),
    m("boot.statistics", Scope::Read, "Boot and microcode requests.", boot_statistics),
    m("boot.requests", Scope::Read, "The boot requests heard, newest first {number?, xns?, limit? (500)}: who asked, for which number and file, and the result (sent, noMapping, fileMissing, fileEmpty, serviceOff, failed).", boot_requests),
    m("boot.presets", Scope::Read, "The boot presets: the sets of boot files each kind of machine needs.", boot_presets),
    m("boot.preset.files", Scope::Read, "A preset's mappings {id, place?} (its files in that [Volume]<Drawer>Folder>, in their own drawers on a [Volume] alone, or where its own paths say): whether each file is on the File Service, what its number is mapped to now, and where the file can be had.", boot_preset_files),
    did("boot.preset.add", Scope::Admin, told::ADD, "the boot mappings of preset {id}", "Add a preset's mappings {id, place?}, replacing those with the same numbers.", boot_preset_add),
    m("boot.profile.files", Scope::Read, "What a Boot Service profile maps {text, place?} (its files in that [Volume]<Drawer>Folder> or on that [Volume], a plain name wherever the file is there, or where its own paths say) → {files (as for a preset), problems: [message of each line left out]}.", boot_profile_files),
    did("boot.profile.add", Scope::Admin, told::ADD, "the boot mappings of a profile", "Add a Boot Service profile's mappings {text, place?}, replacing those with the same numbers; a plain name whose file is not there is left out.", boot_profile_add),
    did("boot.numbers.add", Scope::Admin, told::ADD, "boot mappings", "Map several File Service files at once {mappings: [{hardware, type, number, file}]}, replacing mappings with the same numbers: all of them, or none if one is wrong.", more::boot_numbers_add),
    did("boot.number.set", Scope::Admin, told::MAP, "boot file {number} to {file}", "Map a File Service path ([Volume]<Drawer>Folder>File, with any number of folders) to a boot file number {hardware, type, number, file, replaces?: {number, xns}}.", more::boot_number_set),
    did("boot.number.delete", Scope::Admin, told::DELETE, "the mapping of boot file {number}", "Take a boot file number out of the profile {number, xns? (true; false for a Pup number)}.", more::boot_number_delete),
    m("sms.servers", Scope::Read, "The servers the Server Monitor watches: address, sampling rate, health, up and down times, and the users told of each.", sms::sms_servers),
    did("sms.server.add", Scope::Admin, told::ADD, "monitored server {name}", "Monitor a server found in the Clearinghouse, as Add Monitored Server {name, rate? (minutes, 1-1440; 5)} -> {name, warning}.", sms::sms_server_add),
    did("sms.server.remove", Scope::Admin, told::REMOVE, "monitored server {name}", "Stop monitoring a server, as Remove Monitored Server {name} -> {warning}.", sms::sms_server_remove),
    did("sms.server.rate", Scope::Admin, told::CHANGE, "the sampling rate of {name} to {rate} minutes", "Change a monitored server's sampling rate {name, rate (minutes, 1-1440)}.", sms::sms_server_rate),
    did("sms.server.verify", Scope::Operate, told::CHECK, "the monitored servers[: {name}]", "Poll a monitored server now and register with it again, or every one with no name, while the Server Monitor is started {name?} -> [{name, result}].", sms::sms_server_verify),
    m("chs.workstation", Scope::Read, "A workstation's processor number, workarounds and clock offset from the server's (null without the Clock Offset workaround) {name}.", chs_workstation),
    did("chs.workstation.set", Scope::Admin, told::CHANGE, "workstation {name}", "Set a workstation's processor number and workarounds {name, processor?, workarounds?: [name], clockOffset?: how far its clock is from the server's with the Clock Offset workaround (\"-28y\", \"+1mo -2d 3h\"; units y mo d h m s)}; one left out stays, a null processor removes it.", chs_workstation_set),
    m("chs.workarounds", Scope::Read, "The names of the workarounds a workstation can have.", chs_workarounds),
    did("sms.notification.add", Scope::Admin, told::ADD, "{user} to those told about {server}", "Tell a user when a monitored server goes up or down {server, user, workstation?}.", sms::sms_notification_add),
    did("sms.notification.remove", Scope::Admin, told::REMOVE, "{user} from those told about {server}", "Stop telling a user about a monitored server {server, user}.", sms::sms_notification_remove),
    m("esr.recipients", Scope::Read, "The event recipients this server's Event Site Registration keeps, by client entity.", sms::esr_recipients),
    m("its.status", Scope::Read, "The Interactive Terminal Service's name, resources and sessions.", its::its_status),
    did("its.resources.set", Scope::Admin, told::SET, "the Interactive Terminal Service to {users} users and {pages} file pages", "Set how many users may be on and the file pages each has {users (1-8), pages (0-1250)}.", its::its_resources_set),
    did("its.rename", Scope::Admin, told::RENAME, "the Interactive Terminal Service to {name}", "Register the Interactive Terminal Service under a new name while it is started {name, description?}.", its::its_rename),
    m("librarian.databases", Scope::Read, "The Librarian's databases: readers, writers, authentication level, backup path and whether each is registered.", librarian::librarian_databases),
    did("librarian.database.create", Scope::Admin, told::CREATE, "database {name}", "Create a database {name}.", librarian::librarian_database_create),
    did("librarian.database.destroy", Scope::Admin, told::DELETE, "database {name}", "Destroy a database and its libjects while the Librarian is stopped {name}.", librarian::librarian_database_destroy),
    did("librarian.database.set", Scope::Admin, told::CHANGE, "database {name}", "Change a database's settings {name, readers?, writers?, authentication? (strong, simple), backupPath?, versions? (1-100)}.", librarian::librarian_database_set),
    did("librarian.database.register", Scope::Admin, told::REGISTER, "database {name}", "Register a database in the Clearinghouse {name}.", librarian::librarian_database_register),
    did("librarian.database.unregister", Scope::Admin, told::UNREGISTER, "database {name}", "Take a database out of the Clearinghouse {name}.", librarian::librarian_database_unregister),
    m("librarian.libjects", Scope::Read, "A database's libjects by name, who has each checked out and when each last changed {database, match?, checkedOut?, offset?, limit? (100)} -> {libjects, total}.", librarian::librarian_libjects),
    did("librarian.libject.checkin", Scope::Operate, told::CHECK, "{name} in to database {database}", "Check a libject in without new contents {database, name}.", librarian::librarian_libject_checkin),
    did("librarian.backup", Scope::Operate, told::BACK_UP, "the Librarian's databases", "Back up every database that has a backup path now -> [{database, ok, error?}].", librarian::librarian_backup),
    m("rbs.status", Scope::Read, "The Remote Batch Service's name, port, the partner it runs with and how received data is taken now.", rbs::rbs_status),
    m("rbs.partners", Scope::Read, "Communication partners, as Show Partner shows them (the SIGNON statement to administrators only).", rbs::rbs_partners),
    m("rbs.statistics", Scope::Read, "Show Statistics {sinceReset?} -> {counts, text, started, since, now}.", rbs::rbs_statistics),
    did("rbs.statistics.reset", Scope::Operate, told::RESET, "the Remote Batch Service's statistics", "Reset the incremental statistics, while the service is started.", rbs::rbs_statistics_reset),
    did("rbs.partner.delete", Scope::Admin, told::DELETE, "communication partner {name}", "Delete a communication partner while the service is started {name}.", rbs::rbs_partner_delete),
    did("rbs.port.put", Scope::Admin, told::CHANGE, "the Remote Batch Service's port {port.name}", "Add or change the RS-232-C port while the service is started {port: {name, description?, duplex (full, half), speed, autodialer, autostart, address}}.", rbs::rbs_port_put),
    did("rbs.port.delete", Scope::Admin, told::DELETE, "the Remote Batch Service's port", "Delete the RS-232-C port while the service is started.", rbs::rbs_port_delete),
    did("rbs.interpretation.set", Scope::Admin, told::CHANGE, "the Remote Batch Service's interpretation", "Set Interpretation until the service stops {interpretation: {default, fileType?, dcn? ({print, punch} or null), etx?}}; each interpretation is dp, wp, xns or uninterpreted.", rbs::rbs_interpretation_set),
    m("pcfs.status", Scope::Read, "The PC File Service's name, session limit, net shares, sessions, open files and statistics.", pcfs::pcfs_status),
    did("pcfs.set", Scope::Admin, told::CHANGE, "the PC File Service's name or session limit", "Change the name PCs call the service by and how many may use it at once {name?, sessionLimit? (1 to 20)}; a started service starts again.", pcfs::pcfs_set),
    did("pcfs.share.add", Scope::Admin, told::ADD, "net share {name}", "Offer a directory to PCs {volume, pathname, name? (its pathname if PCs can use that), password? (8 characters), rights? (read, write, readWrite, writeCreate, readWriteCreate)} -> {name}.", pcfs::pcfs_share_add),
    did("pcfs.share.change", Scope::Admin, told::CHANGE, "net share {name}", "Change a net share for PCs that connect from now on {name, password?, rights?}.", pcfs::pcfs_share_change),
    did("pcfs.share.remove", Scope::Admin, told::REMOVE, "net share {name}", "Take a net share off the list and away from the PCs that use it {name}.", pcfs::pcfs_share_remove),
    did("pcfs.file.close", Scope::Operate, told::CLOSE, "{pathname} on {volume}", "Close a file PCs have open {volume, pathname}.", pcfs::pcfs_file_close),
    did("pcfs.statistics.reset", Scope::Operate, told::RESET, "the PC File Service's statistics[ for {volume}]", "Reset the statistics {volume?}.", pcfs::pcfs_statistics_reset),
    m("gws.status", Scope::Read, "The 850/860 Gateway Service's configuration, line state and statistics.", gws::gws_status),
    did("gws.config.put", Scope::Admin, told::CHANGE, "the 850/860 Gateway Service's configuration", "Add or change the configuration while the service is started {clerk, duplex? (full, half), speed?, address}.", gws::gws_config_put),
    did("gws.config.delete", Scope::Admin, told::DELETE, "the 850/860 Gateway Service's configuration", "Delete the configuration while the service is started.", gws::gws_config_delete),
    m("cms.status", Scope::Read, "The Communications Monitoring Service's profile, the ports it can watch, the working logs and whether logging.", cms::cms_status),
    did("cms.profile.set", Scope::Admin, told::CHANGE, "the monitoring profile", "Change the monitoring profile while the service is started; logging stops {profile: {protocol?, level?, bytes?, entries?, comment?, statistics?, format?, line?, logName?, remote? ({dir, maxLogs, every} or null)}}.", cms::cms_profile_set),
    did("cms.logging.start", Scope::Operate, told::START, "communications logging", "Start Logging into the next working log -> {log, lineReset}.", cms::cms_logging_start),
    did("cms.logging.stop", Scope::Operate, told::STOP, "communications logging", "Stop Logging.", cms::cms_logging_stop),
    m("cms.log", Scope::Read, "A working log as Show Log shows it {log: 1 or 2, format? (hex, octal, ascii, ebcdic)} -> {text, entries}.", cms::cms_log),
    m("adobe.systems", Scope::Read, "The Adobe Service's clients in a call and its AR systems, with their parameters, fields and update lists.", adobe::adobe_systems),
    did("adobe.system.set", Scope::Admin, told::CHANGE, "AR system {name}", "Change an AR system's location, next submit number or update times while the service is started {name, host?, directory?, nextSubmit?, start?, stop? (hh:mm:ss)}.", adobe::adobe_system_set),
    did("adobe.system.register", Scope::Admin, told::REGISTER, "AR system {name}", "Register an AR system in the Clearinghouse {name (fully qualified)}.", adobe::adobe_system_register),
    did("adobe.system.unregister", Scope::Admin, told::UNREGISTER, "AR system {name}", "Unregister an AR system {name (fully qualified)}.", adobe::adobe_system_unregister),
    did("adobe.system.update", Scope::Operate, told::SCHEDULE, "updates of AR system {name}", "Put an AR system's ARs on its update list {name, first?, last?}: all with neither number.", adobe::adobe_system_update),
    m("adobe.system.description", Scope::Read, "An AR system's description file {name} -> {text}.", adobe::adobe_system_description),
    did("adobe.system.destroy", Scope::Admin, told::DELETE, "AR system {name}", "Destroy an AR system while the service is not started {name}.", adobe::adobe_system_destroy),
    m("sessions.list", Scope::Admin, "Who is logged on to the management API, from where and as what.", sessions_list),
    did("sessions.end", Scope::Admin, told::LOG_OFF, "{name}", "Log somebody off the management API {id} -> {name}.", sessions_end),
    by_service("executive.run", Scope::Admin, "Type into an enabled Executive and return what it shows {input}.", executive_run),
    by_service("executive.open", Scope::Admin, "Open an enabled Executive that stays between calls; returns {id, output}.", executive_open),
    m("executive.send", Scope::Admin, "Type keys into an open Executive (RETURN ends a line) and return what it shows {id, keys, wait? (ms)} -> {output, open}.", executive_send),
    m("executive.read", Scope::Admin, "What an open Executive has shown since the last call, waiting up to wait ms (default 250) {id, wait?} -> {output, open}.", executive_read),
    m("executive.close", Scope::Admin, "Log off an open Executive {id}.", executive_close),
];

/// Call a method as `caller`.
pub fn dispatch(server: &Arc<Server>, caller: &Caller, method: &str, params: &Value) -> Result<Value, Fault> {
    let Some(m) = METHODS.iter().find(|m| m.name == method) else { return Err(Fault::new(NO_METHOD, format!("no method \"{method}\""))) };
    if caller.scope < m.scope {
        return Err(Fault::new(FORBIDDEN, format!("{} needs {} access", m.name, m.scope.name())));
    }
    if !(params.is_object() || params.is_null()) {
        return Err(bad("params must be an object"));
    }
    let r = (m.run)(&Call { server, caller, params });
    told::tell(server, m, &caller.name, params, &r);
    r
}

/// A service by its name or its acronym.
fn named_service(text: &str) -> Option<Service> {
    let text = text.trim();
    Service::ALL.into_iter().find(|s| s.name().eq_ignore_ascii_case(text) || s.acronym().eq_ignore_ascii_case(text))
}

// --- System and server ---

fn methods(_: &Call) -> Result<Value, Fault> {
    Ok(Value::Array(METHODS.iter().map(|m| json!({"name": m.name, "scope": m.scope.name(), "summary": m.summary})).collect()))
}

fn whoami(c: &Call) -> Result<Value, Fault> {
    Ok(json!({"name": c.caller.name, "scope": c.caller.scope.name()}))
}

/// server.stop: Stop Server, from the manager.
fn server_stop(c: &Call) -> Result<Value, Fault> {
    if !c.server.request_stop_allowed() {
        return Err(refused("This server is stopped from the program that runs it."));
    }
    c.server.request_stop();
    Ok(Value::Null)
}

fn server_info(c: &Call) -> Result<Value, Fault> {
    let s = c.server;
    Ok(json!({
        "name": s.name(),
        "description": s.profile(profile::SERVER, "Server Description"),
        "version": env!("CARGO_PKG_VERSION"),
        "networkNumber": s.network_number(),
        "pupNetwork": s.pup_network(),
        "processor": format::processor(s.processor()),
        "network": s.attachment(),
        "started": s.started,
        "now": crate::store::now_unix(),
        "prefix": s.prefix.root.display().to_string(),
    }))
}

fn server_log(c: &Call) -> Result<Value, Fault> {
    let limit = c.number("limit")?.unwrap_or(100).clamp(1, 1000);
    if let Some(after) = c.number("after")? {
        return more::server_log_after(c, i64::try_from(after).unwrap_or(i64::MAX), limit as usize);
    }
    let before = c.number("before")?.map_or(i64::MAX, |b| i64::try_from(b).unwrap_or(i64::MAX));
    let conn = c.server.prefix.config.lock();
    let mut q = conn.prepare("SELECT id, time, source, message, id IN (SELECT line FROM log_failures) FROM (SELECT * FROM log WHERE id < ?1 ORDER BY id DESC LIMIT ?2) ORDER BY id").map_err(|e| refused(e.to_string()))?;
    let rows = q
        .query_map(rusqlite::params![before, limit as i64], |r| Ok(json!({"id": r.get::<_, i64>(0)?, "time": r.get::<_, i64>(1)?, "source": r.get::<_, String>(2)?, "message": r.get::<_, String>(3)?, "failed": r.get::<_, bool>(4)?})))
        .map_err(|e| refused(e.to_string()))?;
    Ok(Value::Array(rows.flatten().collect()))
}

fn executives(c: &Call) -> Result<Value, Fault> {
    Ok(Value::Array(
        c.server
            .executives()
            .iter()
            .map(|e| {
                let user = e.user();
                json!({"host": e.host, "created": e.created, "lastActivity": e.last_activity(), "user": user.as_ref().map(|(u, _)| u.name.clone()), "enabled": user.is_some_and(|(_, en)| en)})
            })
            .collect(),
    ))
}

fn stations(c: &Call) -> Result<Value, Fault> {
    use crate::boot_service::requests::Asker;
    use crate::net::hub::Talks;
    let Some(all) = c.server.stations() else { return Ok(Value::Null) };
    let registered = Registered::of(c);
    let requests = c.server.boot.stats.requests.newest();
    let net = c.server.pup_network();
    Ok(all
        .iter()
        .map(|s| {
            let (protocol, processor, address, name) = match s.talks {
                None => (None, None, None, None),
                Some(Talks::Xns(host)) => (Some("XNS"), Some(format_processor(host)), None, registered.name(host)),
                Some(Talks::Pup(host)) => (Some("Pup"), None, Some(format!("{net:o}#{host:o}#")), None),
            };
            let asked = requests.iter().find(|r| match (r.from, s.talks) {
                (Asker::Xns(a), Some(Talks::Xns(b))) => a == b,
                (Asker::Pup { host: a, .. }, Some(Talks::Pup(b))) => a == b,
                (Asker::Xns(_) | Asker::Pup { .. }, Some(Talks::Xns(_) | Talks::Pup(_)) | None) => false,
            });
            let boot = asked.map(|r| json!({"last": r.last, "xns": r.xns, "number": r.number, "file": r.file, "result": r.outcome.code()}));
            json!({"id": s.id, "peer": s.peer, "protocol": protocol, "processor": processor, "address": address, "name": name, "boot": boot})
        })
        .collect())
}

/// The names machines are registered under, by processor number.
struct Registered(Vec<(Name, Vec<u16>)>);

impl Registered {
    fn of(c: &Call) -> Registered {
        Registered(c.server.chs.items(property::ADDRESS_LIST).unwrap_or_default())
    }

    fn name(&self, host: [u8; 6]) -> Option<String> {
        self.0.iter().find(|(_, item)| crate::xns::client::clearinghouse::read_addresses(item).iter().any(|a| a.host == host)).map(|(n, _)| n.to_string())
    }
}

// --- Services ---

fn services_list(c: &Call) -> Result<Value, Fault> {
    let active = c.server.prefix.active();
    Ok(Value::Array(
        Service::ALL
            .iter()
            .map(|&s| {
                let state = match c.server.state(s) {
                    None => "not run",
                    Some(Run::Started) => "started",
                    Some(Run::Stopped) => "stopped",
                };
                json!({"name": s.name(), "acronym": s.acronym(), "active": active.contains(&s), "state": state})
            })
            .collect(),
    ))
}

fn refusal(s: Service, r: Refused) -> Fault {
    refused(match r {
        Refused::NotRun => format!("{} is not run.", s.name()),
        Refused::AlreadyRun => format!("{} is already run.", s.name()),
        Refused::AlreadyStarted => format!("{} is already started.", s.name()),
        Refused::AlreadyStopped => format!("{} is already stopped.", s.name()),
        Refused::NotInstalled => format!("{} is not installed.", s.name()),
    })
}

fn services_run(c: &Call) -> Result<Value, Fault> {
    let s = c.service()?;
    c.server.run_service(s).map_err(|r| refusal(s, r))?;
    Ok(Value::Null)
}

fn services_start(c: &Call) -> Result<Value, Fault> {
    let s = c.service()?;
    c.server.start_service(s).map_err(|r| refusal(s, r))?;
    Ok(Value::Null)
}

fn services_stop(c: &Call) -> Result<Value, Fault> {
    let s = c.service()?;
    c.server.stop_service(s).map_err(|r| refusal(s, r))?;
    Ok(Value::Null)
}

fn set_active(c: &Call, on: bool) -> Result<Value, Fault> {
    let s = c.service()?;
    c.server.prefix.set_active(s, on).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}

fn services_activate(c: &Call) -> Result<Value, Fault> {
    set_active(c, true)
}

fn services_deactivate(c: &Call) -> Result<Value, Fault> {
    set_active(c, false)
}

fn services_enable(c: &Call) -> Result<Value, Fault> {
    let s = c.service()?;
    c.server.enable_service(s).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}

fn services_disable(c: &Call) -> Result<Value, Fault> {
    let s = c.service()?;
    c.server.disable_service(s).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}

// --- Profile ---

fn kind(k: Kind) -> Value {
    match k {
        Kind::Text => json!({"type": "text"}),
        Kind::Name => json!({"type": "name"}),
        Kind::Number { min, max } => json!({"type": "number", "min": min, "max": max}),
        Kind::Network => json!({"type": "network"}),
        Kind::Choice(list) => json!({"type": "choice", "choices": list}),
        Kind::Address => json!({"type": "address"}),
        Kind::Addresses => json!({"type": "addresses"}),
        Kind::Adapter => json!({"type": "adapter"}),
        Kind::Processor => json!({"type": "processor"}),
        Kind::Offset => json!({"type": "offset"}),
        Kind::Zone => json!({"type": "zone"}),
    }
}

/// The value of an entry that is to be confirmed, and why.
fn risk(e: &profile::Entry) -> Value {
    let Kind::Choice(list) = e.kind else { return Value::Null };
    list.iter().find_map(|v| profile::risk(e, v).map(|why| json!({"value": v, "why": why}))).unwrap_or(Value::Null)
}

fn profile_get(c: &Call) -> Result<Value, Fault> {
    let section = c.text_or("section", "")?;
    let entries = profile::PROFILE.iter().filter(|e| section.is_empty() || e.section.eq_ignore_ascii_case(section));
    Ok(Value::Array(
        entries
            .map(|e| json!({"section": e.section, "entry": e.entry, "value": c.server.profile(e.section, e.entry), "default": e.default, "kind": kind(e.kind), "risk": risk(e)}))
            .collect(),
    ))
}

fn profile_set(c: &Call) -> Result<Value, Fault> {
    let (section, entry) = (c.text("section")?, c.text("entry")?);
    let e = profile::entries(section).find(|e| e.entry.eq_ignore_ascii_case(entry)).ok_or_else(|| bad(format!("no profile entry \"{section}\" / \"{entry}\"")))?;
    let value = profile::check(e.kind, c.text("value")?).map_err(bad)?;
    c.server.set_profile(e, &value).map_err(refused)?;
    c.server.reconfigure();
    Ok(json!({"section": e.section, "entry": e.entry, "value": value}))
}

// --- Clearinghouse ---

fn ch(e: &chs::Error) -> Fault {
    refused(crate::exec::chs::problem(e))
}

fn chs_objects(c: &Call) -> Result<Value, Fault> {
    let pattern = Name::parse(&c.server.qualify(c.text_or("pattern", "*")?), &Name::default());
    let prop = match c.number("property")? {
        None => property::ALL,
        Some(p) => u32::try_from(p).map_err(|_| bad("\"property\" is out of range"))?,
    };
    let names = c.server.chs.list_objects(&pattern, prop).map_err(|e| ch(&e))?;
    if c.flag("detail")?.unwrap_or(false) {
        return more::chs_objects_detail(c, names.iter().map(|o| Name::new(o, &pattern.domain, &pattern.organization)).collect());
    }
    Ok(Value::Array(names.into_iter().map(|o| Value::String(Name::new(&o, &pattern.domain, &pattern.organization).to_string())).collect()))
}

fn chs_object(c: &Call) -> Result<Value, Fault> {
    let db = &c.server.chs;
    let (name, props) = db.properties(&c.name("name")?).map_err(|e| ch(&e))?;
    let aliases = db.aliases_of(&name).map(|(_, a)| a).unwrap_or_default();
    let mut out = Vec::new();
    for &p in &props {
        if let Ok((_, members)) = db.retrieve_members(&name, p) {
            out.push(json!({"property": p, "type": "group", "members": members.iter().map(ToString::to_string).collect::<Vec<_>>()}));
        } else if let Ok((_, words)) = db.retrieve_item(&name, p) {
            out.push(json!({"property": p, "type": "item", "words": words, "text": chs::item_string(&words)}));
        }
    }
    let kind = crate::xns::kind_of(&props);
    let description = kind.and_then(|(p, _)| db.retrieve_item(&name, p).ok()).and_then(|(_, w)| chs::item_string(&w));
    let home = if kind.is_some_and(|(p, _)| p == property::USER) {
        db.retrieve_item(&name, property::USER_DATA).ok().and_then(|(_, w)| crate::exec::chs::home_of(&w)).filter(|h| !h.object.is_empty()).map(|h| h.to_string())
    } else {
        None
    };
    Ok(json!({
        "name": name.to_string(),
        "kind": kind.map(|(_, k)| k),
        "description": description,
        "home": home,
        "memberOf": member_of(db, &name),
        "aliases": aliases.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "properties": out,
        "password": db.simple_key(&name).is_some(),
    }))
}

/// The groups that list the object as a member, in any domain here.
fn member_of(db: &chs::Database, name: &Name) -> Vec<String> {
    let domains = db.all_domains().unwrap_or_default();
    domains
        .into_iter()
        .flat_map(|(organization, domain)| {
            let groups = db.list_objects(&Name { organization: organization.clone(), domain: domain.clone(), object: "*".into() }, property::USER_GROUP).unwrap_or_default();
            groups.into_iter().map(move |g| Name::new(&g, &domain, &organization))
        })
        .filter(|g| db.retrieve_members(g, property::MEMBERS).is_ok_and(|(_, m)| m.iter().any(|m| m.same(name))))
        .map(|g| g.to_string())
        .collect()
}

fn done(r: chs::Result<Name>) -> Result<Value, Fault> {
    r.map(|n| Value::String(n.to_string())).map_err(|e| ch(&e))
}

fn chs_create(c: &Call) -> Result<Value, Fault> {
    let n = c.name("name")?;
    let db = &c.server.chs;
    if !db.domain_exists(&n.organization, &n.domain) {
        return Err(refused(format!("No domain {}:{}.", n.domain, n.organization)));
    }
    done(db.create_object(&n))
}

fn chs_delete(c: &Call) -> Result<Value, Fault> {
    done(c.server.chs.delete_object(&c.name("name")?))
}

fn chs_alias_add(c: &Call) -> Result<Value, Fault> {
    done(c.server.chs.create_alias(&c.name("alias")?, &c.name("name")?))
}

fn chs_alias_delete(c: &Call) -> Result<Value, Fault> {
    done(c.server.chs.delete_alias(&c.name("alias")?))
}

fn chs_item_set(c: &Call) -> Result<Value, Fault> {
    let item = match (c.params.get("text").and_then(Value::as_str), c.params.get("words").and_then(Value::as_array)) {
        (Some(t), None) => chs::string_item(t),
        (None, Some(ws)) => ws.iter().map(|w| w.as_u64().and_then(|w| u16::try_from(w).ok())).collect::<Option<Vec<u16>>>().ok_or_else(|| bad("\"words\" are 16-bit numbers"))?,
        _ => return Err(bad("give one of \"text\" or \"words\"")),
    };
    if item.len() > 500 {
        return Err(bad("an item is at most 500 words"));
    }
    done(c.server.chs.set_item(&c.name("name")?, c.property()?, &item))
}

fn chs_property_delete(c: &Call) -> Result<Value, Fault> {
    done(c.server.chs.delete_property(&c.name("name")?, c.property()?))
}

fn chs_member_add(c: &Call) -> Result<Value, Fault> {
    let (n, p, typed) = (c.name("name")?, c.property()?, c.name("member")?);
    let db = &c.server.chs;
    // A pattern is kept as typed; a name is the object it names (Add Member).
    let who = if typed.object.contains('*') { typed } else { db.lookup(&typed).unwrap_or(typed) };
    match db.retrieve_members(&n, p) {
        Ok(_) => done(db.add_member(&n, p, &who)),
        // No group yet: make one with this member.
        Err(chs::Error::Property(chs::PropertyProblem::Missing, _)) => done(db.add_group(&n, p, &[who])),
        Err(e) => Err(ch(&e)),
    }
}

fn chs_member_delete(c: &Call) -> Result<Value, Fault> {
    done(c.server.chs.delete_member(&c.name("name")?, c.property()?, &c.name("member")?))
}

fn chs_password_set(c: &Call) -> Result<Value, Fault> {
    let n = c.server.chs.distinguished(&c.name("name")?).ok_or_else(|| refused("No such name."))?;
    c.server.chs.set_password(&n, c.text("password")?).map_err(|e| ch(&e))?;
    Ok(Value::String(n.to_string()))
}

fn chs_user_add(c: &Call) -> Result<Value, Fault> {
    let n = c.name("name")?;
    let home = match c.params.get("fileService") {
        None | Some(Value::Null) => None,
        Some(_) => Some(c.name("fileService")?),
    };
    let description = c.text_or("description", &n.object)?.to_string();
    let aliases = match c.params.get("aliases") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a.iter().map(|v| v.as_str().filter(|t| !t.trim().is_empty()).map(|t| Name::parse(&c.server.qualify(t), &Name::default())).ok_or_else(|| bad("\"aliases\" must be a list of names"))).collect::<Result<Vec<_>, _>>()?,
        Some(_) => return Err(bad("\"aliases\" must be a list of names")),
    };
    let db = &c.server.chs;
    crate::xns::add_user(db, &n, c.text("password")?, home.as_ref(), &description).map_err(|e| ch(&e))?;
    for a in &aliases {
        db.create_alias(a, &n).map_err(|e| ch(&e))?;
    }
    Ok(Value::String(n.to_string()))
}

fn chs_group_add(c: &Call) -> Result<Value, Fault> {
    done(crate::xns::add_group(&c.server.chs, &c.name("name")?, c.text_or("description", "")?))
}

fn chs_workstation_add(c: &Call) -> Result<Value, Fault> {
    // Checked first: a wrong number adds nothing.
    let processor = c.processor()?;
    let db = &c.server.chs;
    let n = crate::xns::add_workstation(db, &c.name("name")?, c.text_or("description", "")?).map_err(|e| ch(&e))?;
    if processor.is_some() {
        db.set_workstation(&n, c.server.here().net, &Workstation { processor, ..Workstation::default() }).map_err(|e| ch(&e))?;
    }
    done(Ok(n))
}

fn chs_workarounds(_: &Call) -> Result<Value, Fault> {
    Ok(json!(Workaround::ALL.iter().map(|w| w.name()).collect::<Vec<_>>()))
}

fn chs_workstation(c: &Call) -> Result<Value, Fault> {
    let w = c.server.chs.workstation(&c.name("name")?).map_err(|e| ch(&e))?;
    Ok(json!({
        "processor": w.processor.map(format_processor),
        "workarounds": w.workarounds.iter().map(|w| w.name()).collect::<Vec<_>>(),
        "clockOffset": w.clock.map(|c| c.offset.to_string()),
    }))
}

fn chs_workstation_set(c: &Call) -> Result<Value, Fault> {
    let n = c.name("name")?;
    let db = &c.server.chs;
    let mut w = db.workstation(&n).map_err(|e| ch(&e))?;
    if c.params.get("processor").is_some() {
        w.processor = c.processor()?;
    }
    if let Some(names) = c.params.get("workarounds") {
        let names = names.as_array().ok_or_else(|| bad("\"workarounds\" must be a list of names"))?;
        w.workarounds = names.iter().map(|v| v.as_str().and_then(Workaround::parse).ok_or_else(|| bad(format!("There is no workaround {v}.")))).collect::<Result<_, _>>()?;
    }
    if w.processor.is_none() && !w.workarounds.is_empty() {
        return Err(bad("A workstation with workarounds needs its processor number."));
    }
    if w.workarounds.contains(&Workaround::ClockOffset) {
        if let Some(offset) = c.params.get("clockOffset").filter(|v| !v.is_null()) {
            let offset = offset.as_str().and_then(ClockOffset::parse).ok_or_else(|| bad("\"clockOffset\" must be a clock offset, such as \"-28y\" or \"+1mo -2d 3h\""))?;
            if !w.set_offset(offset, c.server.now()) {
                return Err(bad("That clock offset is too large."));
            }
        }
        if w.clock.is_none() {
            return Err(bad("The Clock Offset workaround needs its \"clockOffset\"."));
        }
    }
    done(db.set_workstation(&n, c.server.here().net, &w))
}

fn chs_print_service_add(c: &Call) -> Result<Value, Fault> {
    let n = c.name("name")?;
    let net = crate::genesis::parse_network(c.text("network")?).map_err(bad)?;
    let host = c.processor()?.ok_or_else(|| bad("\"processor\" (a processor number) is required"))?;
    let db = &c.server.chs;
    if db.distinguished(&n).is_some() {
        return Err(refused(format!("{n} is already registered.")));
    }
    let addr = crate::xns::idp::Addr { net: net.to_be_bytes(), host, socket: crate::xns::COURIER_SOCKET };
    done(crate::xns::add_print_service(db, &n, c.text_or("description", "")?, addr))
}

fn chs_description_set(c: &Call) -> Result<Value, Fault> {
    done(crate::xns::set_description(&c.server.chs, &c.name("name")?, c.text("description")?))
}

fn chs_home_set(c: &Call) -> Result<Value, Fault> {
    let home = match c.params.get("fileService").and_then(Value::as_str).map(str::trim) {
        None | Some("") => None,
        Some(_) => Some(c.name("fileService")?),
    };
    done(crate::xns::set_home(&c.server.chs, &c.name("name")?, home.as_ref()))
}

// --- File Service ---

fn fs_volume_create(c: &Call) -> Result<Value, Fault> {
    let n = c.name("name")?.to_string();
    if let Some(why) = crate::volumes::volume_name_problem(&n) {
        return Err(bad(why));
    }
    match c.server.fs.create(&n).map_err(|e| refused(e.to_string()))? {
        Added::Yes => {}
        Added::Exists => return Err(refused(format!("Volume {n} already exists."))),
        Added::Full => return Err(refused("Volume limit exceeded.")),
    }
    Ok(Value::String(n))
}

fn fs_volume_state(c: &Call) -> Result<Value, Fault> {
    let n = c.name("name")?.to_string();
    use crate::volumes::State;
    let to = State::named(c.text("state")?).ok_or_else(|| bad("\"state\" is closed, open or online"))?;
    if c.server.fs.volume(&n).map_err(|e| refused(e.to_string()))?.is_none() {
        return Err(refused(format!("No volume {n}.")));
    }
    match to {
        State::Online => c.server.volume_online(&n).map_err(|e| refused(e.to_string()))?,
        State::Open | State::Closed => c.server.volume_offline(&n, to).map_err(|e| refused(e.to_string()))?,
    }
    Ok(Value::Null)
}

fn fs_drawer_add(c: &Call) -> Result<Value, Fault> {
    let volume = c.name("volume")?.to_string();
    let owner = c.name("owner")?.to_string();
    let limit = u32::try_from(c.number("pageLimit")?.unwrap_or(0)).map_err(|_| bad("\"pageLimit\" is out of range"))?;
    let name = c.text("name")?;
    if name.trim().is_empty() {
        return Err(bad("a drawer name is 1 to 100 characters"));
    }
    if let Some(why) = crate::volumes::drawer_name_problem(name.trim()) {
        return Err(bad(why));
    }
    let path = c.text_or("path", "")?;
    let added = if path.is_empty() { c.server.fs.add_drawer(&volume, name.trim(), &owner, limit) } else { c.server.fs.add_host_drawer(&volume, name.trim(), &owner, std::path::Path::new(path)) };
    match added.map_err(|e| refused(e.to_string()))? {
        Added::Yes => {}
        Added::Exists => return Err(refused(format!("Drawer {name} already exists."))),
        Added::Full => return Err(refused("The volume holds no more file drawers.")),
    }
    c.server.volumes_changed();
    Ok(Value::Null)
}

fn fs_drawer_delete(c: &Call) -> Result<Value, Fault> {
    let (volume, name) = (c.name("volume")?.to_string(), c.text("name")?);
    if c.server.filing_activity.in_use(&volume, name, std::path::Path::new("")) {
        return Err(refused("That file drawer is in use.  Please try again later."));
    }
    c.server.fs.delete_drawer(&volume, name).map_err(|e| refused(e.to_string()))?;
    c.server.volumes_changed();
    Ok(Value::Null)
}

// --- Mail Service ---

fn mail_mailboxes(c: &Call) -> Result<Value, Fault> {
    let all = c.server.mail.mailbox_sizes().map_err(|e| refused(e.to_string()))?;
    Ok(all.into_iter().map(|(name, messages, new)| json!({"name": name, "messages": messages, "new": new})).collect())
}

/// Add Mailbox as the Executive does: the user must be registered, and the
/// mailbox is recorded in the user's Clearinghouse entry, which is what a
/// workstation reads to find it.  A mailbox in the store whose entry lacks
/// the property (as this call made them before) gets the property.
fn mail_mailbox_add(c: &Call) -> Result<Value, Fault> {
    let typed = c.name("name")?;
    let u = c.server.chs.lookup(&typed).map_err(|_| refused(format!("{typed} is not registered.")))?;
    let stored = c.server.mail.has_mailbox(&u.to_string());
    let recorded = c.server.chs.retrieve_item(&u, crate::chs::property::MAILBOXES).is_ok();
    match (stored, recorded) {
        (true, true) => return Err(refused(format!("{u} already has a mailbox."))),
        (false, true) => return Err(refused(format!("{u} has a mailbox registered on another server; Add Mailboxes in the Executive moves it here."))),
        _ => {}
    }
    crate::exec::ms::give_mailbox(c.server, &u).map_err(refused)?;
    Ok(Value::String(u.to_string()))
}

fn mail_mailbox_delete(c: &Call) -> Result<Value, Fault> {
    let typed = c.name("name")?;
    let u = c.server.chs.lookup(&typed).unwrap_or(typed);
    if !c.server.mail.has_mailbox(&u.to_string()) {
        return Err(refused(format!("{u} has no mailbox.")));
    }
    crate::exec::ms::take_mailbox(c.server, &u).map_err(refused)?;
    Ok(Value::Null)
}

// --- External Communication Service ---

fn port_json(server: &Server, p: &crate::ecs::Port) -> Value {
    use crate::ecs::{DATA_BITS, PARITIES, SPEEDS, STOP_BITS, USES};
    use std::sync::atomic::Ordering::Relaxed;
    let stats = server.ecs.statistics(p.line);
    let label = |t: &[&'static str], i: u8| -> &'static str { t.get(usize::from(i)).copied().unwrap_or("") };
    json!({
        "name": p.name, "description": p.description, "line": p.line,
        "use": label(USES, p.usage), "dataBits": label(DATA_BITS, p.data_bits), "parity": label(PARITIES, p.parity),
        "stopBits": label(STOP_BITS, p.stop_bits), "speed": label(SPEEDS, p.speed), "fullDuplex": p.full_duplex,
        "flow": p.flow.map(|(on, off)| json!({"xon": on, "xoff": off})), "dce": p.dce, "autodialer": p.dialer != crate::ecs::Dialer::None, "autodialerType": p.dialer.label(),
        "access": p.access, "autoIts": p.auto_its, "host": p.host, "protocol": p.protocol.label(), "terminalType": p.terminal_type, "sshUser": p.ssh_user, "sshKeyState": p.ssh_key.state(), "sshHostKey": server.ecs.host_key(p).map(|k| k.fingerprint), "dialIn": p.dial_in, "dialInError": server.ecs.dial_ins.problem(p.line), "nrzi": p.nrzi, "idleFlags": p.idle_flags,
        "statistics": {"sent": stats.sent.load(Relaxed), "received": stats.received.load(Relaxed), "connections": stats.connections.load(Relaxed), "denied": stats.denied.load(Relaxed), "inUse": stats.in_use.load(Relaxed)},
    })
}

fn host_json(server: &Server, h: &crate::ecs::hosts::Host) -> Value {
    use crate::ecs::hosts::LANGUAGES;
    let controllers: Vec<Value> = h
        .controllers
        .iter()
        .map(|k| json!({"address": k.address, "xid": k.xid, "buffer": k.buffer, "ports": k.ports, "access": k.access, "language": LANGUAGES.get(usize::from(k.language)).copied().unwrap_or("")}))
        .collect();
    let default = server.ecs.default_host(&h.port, h.family).ok().flatten().is_some_and(|d| d.eq_ignore_ascii_case(&h.name));
    json!({"name": h.name, "description": h.description, "port": h.port, "phone": h.phone, "address": h.address, "default": default, "controllers": controllers})
}

fn host_family(name: Option<&str>) -> Result<crate::ecs::hosts::Family, Fault> {
    use crate::ecs::hosts::Family;
    match name {
        None => Ok(Family::Ibm3270),
        Some(n) => Family::ALL
            .into_iter()
            .find(|f| f.name().eq_ignore_ascii_case(n.trim()))
            .ok_or_else(|| bad(format!("\"family\" is one of: {}", Family::ALL.map(Family::name).join(", ")))),
    }
}

/// A port for a new host, on a line and by a name that are free; it is not
/// kept yet.
fn backing_port(c: &Call, host_name: &str, link: &str) -> Result<crate::ecs::Port, Fault> {
    use crate::ecs::{Port, BSC, LAST_LOCAL_LINE, SNA};
    let usage = if link.eq_ignore_ascii_case("SNA") {
        SNA
    } else if link.eq_ignore_ascii_case("BSC") {
        BSC
    } else {
        return Err(bad("\"createPort\" is \"BSC\" or \"SNA\""));
    };
    let ports = c.server.ecs.ports().map_err(|e| refused(e.to_string()))?;
    let line = (0..=LAST_LOCAL_LINE)
        .find(|n| !ports.iter().any(|p| p.line == *n))
        .ok_or_else(|| refused("No free local RS-232-C line (0 to 63)."))?;
    let base = format!("{}Port", host_name.split(':').next().unwrap_or(host_name));
    let mut name = c.server.qualify(&base);
    let mut n = 2u32;
    while c.server.ecs.port(&name).map_err(|e| refused(e.to_string()))?.is_some()
        || c.server.chs.lookup(&crate::chs::Name::parse(&name, &crate::chs::Name::default())).is_ok()
    {
        name = c.server.qualify(&format!("{base}{n}"));
        n += 1;
    }
    Ok(Port {
        name,
        description: format!("{} port for {}", if usage == SNA { "SNA" } else { "BSC" }, host_name.split(':').next().unwrap_or(host_name)),
        line,
        usage,
        speed: 12,
        full_duplex: true,
        idle_flags: true,
        ..Port::default()
    })
}

fn controllers_from_json(v: &Value, f: crate::ecs::hosts::Family, bsc: bool) -> Result<Vec<crate::ecs::hosts::Controller>, Fault> {
    use crate::ecs::hosts::{Controller, BUFFERS, LANGUAGES, MAX_CONTROLLERS, PORTS, SIEMENS_ADDRESSES, xid_ok};
    let arr = v.as_array().ok_or_else(|| bad("\"controllers\" must be an array"))?;
    if arr.is_empty() || arr.len() > MAX_CONTROLLERS {
        return Err(bad(format!("\"controllers\" has 1 to {MAX_CONTROLLERS} entries")));
    }
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let obj = item.as_object().ok_or_else(|| bad("each controller must be an object"))?;
        let base = Controller::offered(f, bsc);
        let addr_range = match (f, bsc) {
            (crate::ecs::hosts::Family::Siemens9750, _) => SIEMENS_ADDRESSES,
            (_, true) => 0..=31,
            (_, false) => 1..=255,
        };
        let address = match obj.get("address") {
            Some(a) => a.as_u64().and_then(|n| u8::try_from(n).ok()).filter(|n| addr_range.contains(n)).ok_or_else(|| bad(format!("\"address\" must be in {}..={}", addr_range.start(), addr_range.end())))?,
            None => base.address.clamp(*addr_range.start(), *addr_range.end()),
        };
        let ports = match obj.get("ports") {
            Some(p) => p.as_u64().and_then(|n| u8::try_from(n).ok()).filter(|n| PORTS.contains(n)).ok_or_else(|| bad(format!("\"ports\" must be in {}..={}", PORTS.start(), PORTS.end())))?,
            None => base.ports,
        };
        let buffer = match obj.get("buffer") {
            Some(b) => b.as_u64().and_then(|n| u16::try_from(n).ok()).filter(|n| BUFFERS.contains(n)).ok_or_else(|| bad(format!("\"buffer\" must be in {}..={}", BUFFERS.start(), BUFFERS.end())))?,
            None => base.buffer,
        };
        let xid = match obj.get("xid") {
            Some(x) => {
                let s = x.as_str().ok_or_else(|| bad("\"xid\" must be a string"))?.trim();
                if !s.is_empty() && !xid_ok(s) {
                    return Err(bad("\"xid\" must be 5 hex digits or empty"));
                }
                s.to_ascii_uppercase()
            }
            None => String::new(),
        };
        let language = match obj.get("language") {
            Some(l) => {
                let s = l.as_str().ok_or_else(|| bad("\"language\" must be a string"))?.trim();
                LANGUAGES.iter().position(|x| x.eq_ignore_ascii_case(s)).and_then(|i| u8::try_from(i).ok()).ok_or_else(|| bad("\"language\" is not a known controller language"))?
            }
            None => base.language,
        };
        let access = match obj.get("access") {
            Some(a) => a.as_array().ok_or_else(|| bad("\"access\" must be an array of group names"))?.iter().take(usize::from(ports)).map(|g| Ok(g.as_str().ok_or_else(|| bad("each access entry must be a string"))?.trim().to_string())).collect::<Result<Vec<_>, Fault>>()?,
            None => vec![String::new(); usize::from(ports)],
        };
        out.push(Controller { address, xid, buffer, ports, access, language });
    }
    Ok(out)
}

fn ecs_hosts(c: &Call) -> Result<Value, Fault> {
    use crate::ecs::hosts::Family;
    let emulating = c.server.state(Service::ExternalCommunication) == Some(Run::Started);
    let mut families = Vec::new();
    for f in Family::ALL {
        let hosts = c.server.ecs.hosts(f).map_err(|e| refused(e.to_string()))?;
        let hosts: Vec<Value> = hosts.iter().map(|h| host_json(c.server, h)).collect();
        families.push(json!({"family": f.name(), "emulating": emulating, "sessions": c.server.ecs.sessions(f).active(), "hosts": hosts}));
    }
    Ok(Value::Array(families))
}

fn ecs_host_put(c: &Call) -> Result<Value, Fault> {
    use crate::ecs::hosts::{Family, Host};
    let v = c.params.get("host").and_then(Value::as_object).ok_or_else(|| bad("\"host\" (an object) is required"))?;
    let was = match c.params.get("was") {
        None | Some(Value::Null) => None,
        Some(_) => Some(c.name("was")?.to_string()),
    };
    let base = match &was {
        Some(w) => c.server.ecs.any_host(w).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No host {w}.")))?,
        None => Host { family: Family::Ibm3270, name: String::new(), description: String::new(), port: String::new(), phone: String::new(), controllers: Vec::new(), address: String::new() },
    };
    let text = |k: &str| -> Result<Option<&str>, Fault> { v.get(k).map(|x| x.as_str().ok_or_else(|| bad(format!("\"{k}\" must be a string")))).transpose() };
    let f = match text("family")? {
        Some(n) => host_family(Some(n))?,
        None => base.family,
    };
    let name = match text("name")? {
        Some(n) => c.server.qualify(n.trim()),
        None => base.name.clone(),
    };
    if name.is_empty() || name.starts_with(':') {
        return Err(bad("\"name\" is required"));
    }
    let renamed = was.as_deref().is_none_or(|w| !w.eq_ignore_ascii_case(&name));
    if renamed && c.server.ecs.any_host(&name).map_err(|e| refused(e.to_string()))?.is_some() {
        return Err(refused("Duplicate name."));
    }
    if renamed || f != base.family {
        name_free(c, &name, f.property())?;
    }
    let description = text("description")?.map_or_else(|| base.description.clone(), |d| d.chars().take(100).collect());
    let phone = text("phone")?.map_or_else(|| base.phone.clone(), |p| p.trim().to_string());
    if !phone.is_empty() && !crate::ecs::hosts::phone_ok(&phone) {
        return Err(bad("\"phone\" may contain only digits and # * = < > (up to 50 characters)"));
    }
    let address = text("address")?.map_or_else(|| base.address.clone(), |a| a.trim().to_string());
    let mut made = None;
    let (port_name, bsc) = match text("createPort")? {
        Some(link) if !link.trim().is_empty() => {
            if f != Family::Ibm3270 {
                return Err(bad("\"createPort\" is only supported for IBM 3270 hosts"));
            }
            let p = made.insert(backing_port(c, &name, link.trim())?);
            (p.name.clone(), p.bsc())
        }
        _ => {
            let p_name = match text("port")? {
                Some(p) => c.server.qualify(p.trim()),
                None => base.port.clone(),
            };
            if p_name.is_empty() || p_name.starts_with(':') {
                return Err(bad("\"port\" or \"createPort\" is required"));
            }
            let p = c.server.ecs.port(&p_name).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No port {p_name}.")))?;
            if p.family() != Some(f) {
                return Err(bad(format!("Port {} is not configured for {} Emulation.", p.name, f.name())));
            }
            let bsc = p.bsc();
            (p.name, bsc)
        }
    };
    let controllers = match v.get("controllers") {
        Some(cs) => controllers_from_json(cs, f, bsc)?,
        None if !base.controllers.is_empty() => base.controllers.clone(),
        None => vec![crate::ecs::hosts::Controller::offered(f, bsc)],
    };
    let h = Host { family: f, name, description, port: port_name, phone, controllers, address };
    store_host(c, was.as_deref(), &h, made.as_ref())?;
    if v.get("default").and_then(Value::as_bool) == Some(true) {
        c.server.ecs.set_default_host(&h.port, f, &h.name).map_err(|e| refused(e.to_string()))?;
    }
    Ok(host_json(c.server, &h))
}

fn ecs_host_delete(c: &Call) -> Result<Value, Fault> {
    let n = c.name("name")?.to_string();
    let h = c.server.ecs.any_host(&n).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No host {n}.")))?;
    c.server.delete_host(&h.name).map_err(|e| ch(&e))?;
    Ok(Value::Null)
}

fn ecs_host_default(c: &Call) -> Result<Value, Fault> {
    let f = host_family(c.params.get("family").and_then(Value::as_str))?;
    let port = c.name("port")?.to_string();
    let host = c.name("host")?.to_string();
    let p = c.server.ecs.port(&port).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No port {port}.")))?;
    let h = c.server.ecs.host(f, &host).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No {} Host {host}.", f.name())))?;
    c.server.ecs.set_default_host(&p.name, f, &h.name).map_err(|e| refused(e.to_string()))?;
    Ok(host_json(c.server, &h))
}

fn ecs_ports(c: &Call) -> Result<Value, Fault> {
    let ports = c.server.ecs.ports().map_err(|e| refused(e.to_string()))?;
    Ok(Value::Array(ports.iter().map(|p| port_json(c.server, p)).collect()))
}

/// A port from JSON: what is not given keeps `base`'s value.
fn port_from(v: &Map<String, Value>, base: crate::ecs::Port, qualify: &dyn Fn(&str) -> String) -> Result<crate::ecs::Port, Fault> {
    use crate::ecs::ssh::PrivateKey;
    use crate::ecs::{Dialer, Protocol, DATA_BITS, LAST_LOCAL_LINE, PARITIES, PROTOCOLS, SPEEDS, STOP_BITS, USES};
    let is_new = base.name.is_empty();
    let mut p = base;
    let text = |k: &str| -> Result<Option<&str>, Fault> { v.get(k).map(|x| x.as_str().ok_or_else(|| bad(format!("\"{k}\" must be a string")))).transpose() };
    let flag = |k: &str| -> Result<Option<bool>, Fault> { v.get(k).map(|x| x.as_bool().ok_or_else(|| bad(format!("\"{k}\" must be true or false")))).transpose() };
    let pick = |k: &str, t: &[&str]| -> Result<Option<u8>, Fault> {
        let Some(s) = text(k)? else { return Ok(None) };
        t.iter().position(|x| x.eq_ignore_ascii_case(s.trim())).and_then(|i| u8::try_from(i).ok()).map(Some).ok_or_else(|| bad(format!("\"{k}\" is one of: {}", t.join(", "))))
    };
    if let Some(n) = text("name")? {
        p.name = qualify(n);
    }
    if let Some(d) = text("description")? {
        p.description = d.chars().take(100).collect();
    }
    if let Some(l) = v.get("line") {
        p.line = l.as_u64().and_then(|l| u16::try_from(l).ok()).ok_or_else(|| bad("\"line\" is a port number"))?;
    }
    p.usage = pick("use", USES)?.unwrap_or(p.usage);
    p.data_bits = pick("dataBits", DATA_BITS)?.unwrap_or(p.data_bits);
    p.parity = pick("parity", PARITIES)?.unwrap_or(p.parity);
    p.stop_bits = pick("stopBits", STOP_BITS)?.unwrap_or(p.stop_bits);
    p.speed = pick("speed", SPEEDS)?.unwrap_or(p.speed);
    p.full_duplex = flag("fullDuplex")?.unwrap_or(p.full_duplex);
    p.dce = flag("dce")?.unwrap_or(p.dce);
    // "autodialer" alone turns one on (RS366 when none was) or off;
    // "autodialerType" says which.
    p.dialer = match (flag("autodialer")?, text("autodialerType")?) {
        (Some(false), _) => Dialer::None,
        (on, None) if on.is_some() && p.dialer == Dialer::None => Dialer::Rs366,
        (_, None) => p.dialer,
        (_, Some(t)) => Dialer::named(t).ok_or_else(|| bad("\"autodialerType\" is one of: none, Racal-Vadic, Hayes, Ven-Tel, RS366, V25bis, and Hayes command set on a pulse or touch-tone dialed line"))?,
    };
    p.auto_its = flag("autoIts")?.unwrap_or(p.auto_its);
    p.nrzi = flag("nrzi")?.unwrap_or(p.nrzi);
    p.idle_flags = flag("idleFlags")?.unwrap_or(p.idle_flags);
    match v.get("flow") {
        None => {}
        Some(Value::Null) => p.flow = None,
        Some(f) => {
            let ch = |k: &str| f.get(k).and_then(Value::as_u64).and_then(|x| u8::try_from(x).ok()).ok_or_else(|| bad("\"flow\" is {xon, xoff} or null"));
            p.flow = Some((ch("xon")?, ch("xoff")?));
        }
    }
    if let Some(a) = text("access")? {
        p.access = if a.trim().is_empty() { String::new() } else { qualify(a) };
    }
    if let Some(h) = text("host")? {
        p.host = h.trim().to_string();
    }
    p.protocol = pick("protocol", PROTOCOLS)?.and_then(Protocol::at).unwrap_or(p.protocol);
    if let Some(t) = text("terminalType")? {
        let t = t.trim();
        if !crate::ecs::terminal_type_fits(t) {
            return Err(bad("\"terminalType\" is up to 40 ASCII characters, with no spaces"));
        }
        p.terminal_type = t.to_string();
    }
    if let Some(u) = text("sshUser")? {
        let u = u.trim();
        if u.len() > 128 || u.bytes().any(|b| b < 0x20 || b == 0x7f) {
            return Err(bad("\"sshUser\" is up to 128 characters, with no control characters"));
        }
        p.ssh_user = u.to_string();
    }
    match v.get("sshKey") {
        None | Some(Value::Null) => {}
        Some(k) => {
            let k = k.as_str().ok_or_else(|| bad("\"sshKey\" must be a string or null"))?;
            p.ssh_key = if k.is_empty() {
                PrivateKey::None
            } else {
                crate::ecs::ssh_key_valid(k).map_err(bad)?;
                PrivateKey::Pem(k.to_string())
            };
        }
    }
    if let Some(d) = text("dialIn")? {
        p.dial_in = d.trim().to_string();
    }
    // What its use and protocol have no place for goes, as Change RS232C
    // Port has it.
    if !p.emulation() || p.protocol != Protocol::Ssh {
        p.ssh_user.clear();
        p.ssh_key = PrivateKey::None;
    }
    if !p.dial_in() {
        p.dial_in.clear();
    }
    if p.name.is_empty() || p.name.starts_with(':') {
        return Err(bad("\"name\" is required"));
    }
    if p.line == 0 && is_new && !v.contains_key("line") {
        return Err(bad("\"line\" (the local port number, 0 to 63) is required"));
    }
    if p.line > LAST_LOCAL_LINE && crate::ecs::ciu_slot(p.line).is_none() {
        return Err(bad("\"line\" is a local port number (0 to 63) or a Communication Interface Unit's port"));
    }
    Ok(p)
}

fn ecs_port_put(c: &Call) -> Result<Value, Fault> {
    let v = c.params.get("port").and_then(Value::as_object).ok_or_else(|| bad("\"port\" (an object) is required"))?;
    let was = match c.params.get("was") {
        None | Some(Value::Null) => None,
        Some(_) => Some(c.name("was")?.to_string()),
    };
    let base = match &was {
        Some(w) => c.server.ecs.port(w).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No port {w}.")))?,
        None => crate::ecs::Port::default(),
    };
    let q = |n: &str| c.server.qualify(n);
    let was_registered = was.is_some() && base.registered();
    let p = port_from(v, base, &q)?;
    let renamed = was.as_deref().is_none_or(|w| !w.eq_ignore_ascii_case(&p.name));
    if renamed && c.server.ecs.port(&p.name).map_err(|e| refused(e.to_string()))?.is_some() {
        return Err(refused("Duplicate name."));
    }
    if c.server.ecs.line_taken(p.line, was.as_deref()).map_err(|e| refused(e.to_string()))? {
        return Err(refused(format!("Port {} is already in use.", p.line)));
    }
    if p.registered() && (renamed || !was_registered) {
        name_free(c, &p.name, crate::chs::property::RS232C_PORT)?;
    }
    store_port(c, was.as_deref(), &p)?;
    Ok(port_json(c.server, &p))
}

/// Whether a name can be registered as a `kind`: not one of anything else.
fn name_free(c: &Call, name: &str, kind: u32) -> Result<(), Fault> {
    c.server.name_taken(name, kind).map_or(Ok(()), |why| Err(refused(format!("{name}: {why}."))))
}

fn unregistered(e: &crate::chs::Error) -> Fault {
    refused(format!("Name could not be updated in Clearinghouse: Clearinghouse reports {}", crate::exec::chs::problem(e)))
}

/// Keep a port and register it.  A new one that can't be registered is not
/// kept.
fn store_port(c: &Call, was: Option<&str>, p: &crate::ecs::Port) -> Result<(), Fault> {
    c.server.put_port(was, p).map_err(|e| refused(e.to_string()))?.map_err(|e| {
        if was.is_none() {
            let _ = c.server.delete_port(&p.name);
        }
        unregistered(&e)
    })
}

/// Keep a host and register it, with the port made for it if there is one.
/// What is new and can't be registered is not kept.
fn store_host(c: &Call, was: Option<&str>, h: &crate::ecs::hosts::Host, made: Option<&crate::ecs::Port>) -> Result<(), Fault> {
    if let Some(p) = made {
        store_port(c, None, p)?;
    }
    let why = match c.server.put_host(was, h) {
        Ok(Ok(())) => return Ok(()),
        Ok(Err(e)) => {
            // A changed host is kept, and so is the port it now names.
            if was.is_some() {
                return Err(unregistered(&e));
            }
            let _ = c.server.delete_host(&h.name);
            unregistered(&e)
        }
        Err(e) => refused(e.to_string()),
    };
    if let Some(p) = made {
        let _ = c.server.delete_port(&p.name);
    }
    Err(why)
}

/// Forget the key of a port's SSH host: the one it shows next is taken.
fn ecs_port_forget_host_key(c: &Call) -> Result<Value, Fault> {
    let n = c.name("name")?.to_string();
    let p = c.server.ecs.port(&n).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No port {n}.")))?;
    c.server.ecs.forget_host_key(&p).map_err(|e| refused(e.to_string()))?;
    Ok(port_json(c.server, &p))
}

fn ecs_port_delete(c: &Call) -> Result<Value, Fault> {
    let n = c.name("name")?.to_string();
    if c.server.ecs.port(&n).map_err(|e| refused(e.to_string()))?.is_none() {
        return Err(refused(format!("No port {n}.")));
    }
    c.server.delete_port(&n).map_err(|e| ch(&e))?;
    Ok(Value::Null)
}

fn tcp_json(e: &crate::ecs::tcp::Entry) -> Value {
    json!({"name": e.name, "description": e.description})
}

fn ecs_tcp(c: &Call) -> Result<Value, Fault> {
    Ok(c.server.ecs.tcp_entry().map_err(|e| refused(e.to_string()))?.as_ref().map_or(Value::Null, tcp_json))
}

fn ecs_tcp_put(c: &Call) -> Result<Value, Fault> {
    let e = crate::ecs::tcp::Entry { name: c.name("name")?.to_string(), description: c.text_or("description", "")?.trim().to_string() };
    c.server.put_tcp_entry(&e).map_err(refused)?;
    Ok(tcp_json(&e))
}

fn ecs_tcp_delete(c: &Call) -> Result<Value, Fault> {
    c.server.delete_tcp_entry().map_err(refused)?;
    Ok(Value::Null)
}

// --- Internetwork Routing Service ---

fn circuit_json(c: &crate::irs::Circuit, irs: &crate::irs::Router) -> Value {
    let state = match irs.state(c.id) {
        crate::irs::State::Stopped => json!({"state": "stopped"}),
        crate::irs::State::Acquired => json!({"state": "acquired"}),
        crate::irs::State::Up { name, address, net } => json!({"state": "up", "router": name, "address": address, "network": u32::from_be_bytes(net)}),
    };
    let n = irs.counters(c.id).snapshot();
    json!({
        "id": c.id, "description": c.description, "kind": c.kind.text(), "autostart": c.autostart,
        "speed": crate::irs::SPEEDS.get(usize::from(c.speed)).copied().unwrap_or(""), "fullDuplex": c.full_duplex,
        "line": c.line, "phones": c.phones.iter().map(|(n, d)| json!({"number": n, "description": d})).collect::<Vec<_>>(),
        "clusternet": c.clusternet, "status": state,
        "statistics": {"packetsSent": n.packets_sent, "bytesSent": n.bytes_sent, "packetsReceived": n.packets_received, "bytesReceived": n.bytes_received, "packetsRejected": n.packets_rejected, "connections": n.connections, "noAnswer": n.no_answer},
    })
}

fn irs_circuits(c: &Call) -> Result<Value, Fault> {
    let irs = &c.server.irs;
    Ok(Value::Array(irs.circuits().map_err(|e| refused(e.to_string()))?.iter().map(|x| circuit_json(x, irs)).collect()))
}

fn irs_routes(c: &Call) -> Result<Value, Fault> {
    Ok(Value::Array(c.server.irs.routes().iter().map(|r| json!({"network": u32::from_be_bytes(r.net), "hops": r.hops, "circuit": r.via})).collect()))
}

fn circuit_id(c: &Call) -> Result<crate::irs::Circuit, Fault> {
    let id = c.number("id")?.and_then(|i| i64::try_from(i).ok()).ok_or_else(|| bad("\"id\" (a circuit number) is required"))?;
    c.server.irs.circuit(id).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No circuit {id}.")))
}

fn irs_circuit_put(c: &Call) -> Result<Value, Fault> {
    use crate::irs::{valid_line, Circuit, Kind, SPEEDS};
    let v = c.params.get("circuit").and_then(Value::as_object).ok_or_else(|| bad("\"circuit\" (an object) is required"))?;
    let mut x = match v.get("id").and_then(Value::as_i64) {
        Some(id) => c.server.irs.circuit(id).map_err(|e| refused(e.to_string()))?.ok_or_else(|| refused(format!("No circuit {id}.")))?,
        None => Circuit::default(),
    };
    if x.id != 0 && c.server.irs.state(x.id) != crate::irs::State::Stopped {
        return Err(refused("Stop the circuit first."));
    }
    let text = |k: &str| v.get(k).and_then(Value::as_str);
    if let Some(d) = text("description") {
        x.description = d.trim().chars().take(100).collect();
    }
    if let Some(k) = text("kind") {
        x.kind = Kind::ALL.into_iter().find(|t| t.text().eq_ignore_ascii_case(k)).ok_or_else(|| bad("\"kind\" is Auto-dialed, Manually dialed or Dedicated"))?;
    }
    if x.kind == Kind::X25 {
        return Err(refused("No X.25 network has been defined."));
    }
    if let Some(sp) = text("speed") {
        x.speed = SPEEDS.iter().position(|t| t.eq_ignore_ascii_case(sp)).and_then(|i| u8::try_from(i).ok()).ok_or_else(|| bad(format!("\"speed\" is one of: {}", SPEEDS.join(", "))))?;
    }
    x.autostart = v.get("autostart").and_then(Value::as_bool).unwrap_or(x.autostart);
    x.full_duplex = v.get("fullDuplex").and_then(Value::as_bool).unwrap_or(x.full_duplex);
    if let Some(l) = text("line") {
        x.line = l.trim().to_string();
    }
    if let Some(ps) = v.get("phones").and_then(Value::as_array) {
        x.phones = ps.iter().filter_map(|p| Some((p.get("number")?.as_str()?.trim().to_string(), p.get("description").and_then(Value::as_str).unwrap_or("").to_string()))).collect();
    }
    match v.get("clusternet") {
        Some(Value::Null) => x.clusternet = None,
        Some(n) => x.clusternet = Some(n.as_u64().and_then(|n| u32::try_from(n).ok()).filter(|&n| n != 0).ok_or_else(|| bad("\"clusternet\" is a network number"))?),
        None => {}
    }
    if x.kind == Kind::AutoDialed && x.clusternet.is_some() {
        return Err(bad("an auto-dialed circuit is not part of a clusternet"));
    }
    if x.description.is_empty() {
        return Err(bad("\"description\" is required"));
    }
    let lines_ok = if x.kind == Kind::AutoDialed { !x.phones.is_empty() && x.phones.iter().all(|(n, _)| valid_line(n)) } else { valid_line(&x.line) };
    if !lines_ok {
        return Err(bad("a circuit needs a line (host:port to call, :port to answer); an auto-dialed one, phone numbers (host:port)"));
    }
    x.id = c.server.irs.put(&x).map_err(|e| refused(e.to_string()))?;
    Ok(circuit_json(&x, &c.server.irs))
}

fn irs_circuit_delete(c: &Call) -> Result<Value, Fault> {
    let x = circuit_id(c)?;
    if c.server.irs.state(x.id) != crate::irs::State::Stopped {
        return Err(refused("Stop the circuit first."));
    }
    c.server.irs.delete(x.id).map_err(|e| refused(e.to_string()))?;
    Ok(Value::Null)
}

fn irs_circuit_start(c: &Call) -> Result<Value, Fault> {
    if c.server.state(Service::InternetworkRouting) != Some(Run::Started) {
        return Err(refused("Internetwork Routing Service is not started."));
    }
    let x = circuit_id(c)?;
    c.server.irs.start(&x).map_err(refused)?;
    Ok(Value::Null)
}

fn irs_circuit_stop(c: &Call) -> Result<Value, Fault> {
    let x = circuit_id(c)?;
    c.server.irs.stop(x.id);
    Ok(Value::Null)
}

// --- Boot Service ---

/// A boot mapping, with whether its file is on the File Service.
fn boot_entry_json(e: &crate::boot_service::Entry, store: &crate::store::FileStore) -> Value {
    let file = e.name.starts_with(['[', '<']).then(|| crate::BootFile::resolve(&e.name, store)).flatten();
    let size = file.as_ref().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len());
    json!({"number": e.number, "xns": e.xns, "name": e.name, "hardware": e.hardware, "type": e.line().split_whitespace().nth(2), "here": file.is_some(), "size": size})
}

/// The Boot Service profile's entries.
fn boot_profile(c: &Call) -> Vec<crate::boot_service::Entry> {
    let text = c.server.boot.find(crate::boot_service::PROFILE_FILE).and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
    crate::boot_service::parse_profile(&String::from_utf8_lossy(&text)).0
}

fn boot_files(c: &Call) -> Result<Value, Fault> {
    let store = crate::store::FileStore::new(c.server.fs.shares());
    Ok(json!({"profile": boot_profile(c).iter().map(|e| boot_entry_json(e, &store)).collect::<Vec<_>>()}))
}

fn boot_presets(_: &Call) -> Result<Value, Fault> {
    Ok(crate::boot_service::presets::all().iter().map(|p| json!({"id": p.id, "machine": p.machine(), "label": p.label, "needsVolume": p.needs_volume()})).collect())
}

/// The folder or volume `place` names, which must be there; None if it is
/// left out.
fn boot_place(c: &Call) -> Result<Option<crate::boot_service::Place>, Fault> {
    let text = c.text_or("place", "")?.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let place = crate::boot_service::Place::parse(text).ok_or_else(|| refused("Type a folder as [Volume]<Drawer>Folder>."))?;
    let volumes = c.server.fs.volumes().map_err(|e| refused(e.to_string()))?;
    let short = |v: &crate::volumes::Volume| v.name.split(':').next().is_some_and(|n| n.eq_ignore_ascii_case(&place.volume));
    let volume = volumes.into_iter().find(short).ok_or_else(|| refused(format!("No volume {}.", place.volume)))?;
    if let Some((drawer, folders)) = place.folders.split_first() {
        let folders: Vec<_> = folders.iter().cloned().map(files::Step::Name).collect();
        more::fs_folder(c, &volume.name, drawer, folders.iter())?;
    }
    Ok(Some(place))
}

/// The preset `id` names, and its entries at `place` if it is given.
fn boot_preset(c: &Call, store: &crate::store::FileStore) -> Result<(crate::boot_service::presets::Preset, Vec<crate::boot_service::Entry>), Fault> {
    let p = crate::boot_service::presets::find(c.text("id")?).ok_or_else(|| refused("There is no such boot preset."))?;
    let place = boot_place(c)?;
    if p.needs_volume() && place.is_none() {
        return Err(bad("This preset needs a \"place\" for its files."));
    }
    let mut entries = p.entries();
    if let Some(place) = &place {
        entries.iter_mut().for_each(|e| e.place(place, store));
    }
    Ok((p, entries))
}

fn boot_preset_files(c: &Call) -> Result<Value, Fault> {
    let store = crate::store::FileStore::new(c.server.fs.shares());
    let (p, entries) = boot_preset(c, &store)?;
    let mut files = boot_offer(c, &entries, &store);
    for (n, v) in files.iter_mut().enumerate() {
        v["from"] = json!(p.source(n).map(|s| json!({"place": s.place, "url": s.url})));
    }
    Ok(files.into())
}

/// Entries that could be added, each with what its number is mapped to now.
fn boot_offer(c: &Call, entries: &[crate::boot_service::Entry], store: &crate::store::FileStore) -> Vec<Value> {
    let profile = boot_profile(c);
    let offer = |e: &crate::boot_service::Entry| {
        let mut v = boot_entry_json(e, store);
        v["now"] = json!(profile.iter().find(|x| (x.number, x.xns) == (e.number, e.xns)).map(|x| &x.name));
        v
    };
    entries.iter().map(offer).collect()
}

/// The entries of the profile `text`, at `place` if it is given, and the
/// message of each line left out.
fn boot_given_profile(c: &Call, store: &crate::store::FileStore) -> Result<(Vec<crate::boot_service::Entry>, Vec<String>), Fault> {
    let (mut entries, problems) = crate::boot_service::parse_profile(c.text("text")?);
    if let Some(place) = boot_place(c)? {
        entries.iter_mut().for_each(|e| e.place(&place, store));
    }
    Ok((entries, problems))
}

fn boot_profile_files(c: &Call) -> Result<Value, Fault> {
    let store = crate::store::FileStore::new(c.server.fs.shares());
    let (entries, problems) = boot_given_profile(c, &store)?;
    Ok(json!({"files": boot_offer(c, &entries, &store), "problems": problems}))
}

fn boot_profile_add(c: &Call) -> Result<Value, Fault> {
    let store = crate::store::FileStore::new(c.server.fs.shares());
    let (entries, _) = boot_given_profile(c, &store)?;
    let lines: Vec<String> = entries.iter().filter(|e| e.name.starts_with('[')).map(crate::boot_service::Entry::line).collect();
    if lines.is_empty() {
        return Err(refused("None of the profile's files is on the File Service."));
    }
    c.server.boot.merge_entries(crate::boot_service::PROFILE_FILE, &lines, None).map_err(refused)?;
    c.server.reload_boot_profile();
    Ok(json!({"mappings": lines.len()}))
}

fn boot_preset_add(c: &Call) -> Result<Value, Fault> {
    let (p, entries) = boot_preset(c, &crate::store::FileStore::new(c.server.fs.shares()))?;
    let lines: Vec<String> = entries.iter().map(crate::boot_service::Entry::line).collect();
    c.server.boot.merge_entries(crate::boot_service::PROFILE_FILE, &lines, Some(&format!("{} ({})", p.id, p.label))).map_err(refused)?;
    c.server.reload_boot_profile();
    Ok(json!({"mappings": lines.len()}))
}

fn boot_statistics(c: &Call) -> Result<Value, Fault> {
    use std::sync::atomic::Ordering::Relaxed;
    let s = &c.server.boot.stats;
    Ok(json!({"bootRequested": s.boot_requested.load(Relaxed), "bootSent": s.boot_sent.load(Relaxed), "microcodeRequested": s.microcode_requested.load(Relaxed), "microcodeSent": s.microcode_sent.load(Relaxed)}))
}

fn boot_requests(c: &Call) -> Result<Value, Fault> {
    use crate::boot_service::requests::{Asker, KEPT};
    let number = c.number("number")?;
    let xns = c.flag("xns")?;
    let limit = c.number("limit")?.map_or(500, |n| usize::try_from(n).unwrap_or(KEPT));
    let registered = Registered::of(c);
    let requests = c.server.boot.stats.requests.newest().into_iter().filter(|r| number.is_none_or(|n| r.number == n) && xns.is_none_or(|x| r.xns == x)).take(limit);
    Ok(requests
        .map(|r| {
            let (from, name) = match r.from {
                Asker::Xns(host) => (format_processor(host), registered.name(host)),
                Asker::Pup { .. } => (r.from.to_string(), None),
            };
            json!({"first": r.first, "last": r.last, "count": r.count, "from": from, "name": name, "xns": r.xns, "number": r.number, "file": r.file, "result": r.outcome.code()})
        })
        .collect())
}

// --- Who is logged on ---

/// When a session was last used, in seconds since 1970.
fn last_used<P>(s: &Session<P>) -> u64 {
    (std::time::SystemTime::now() - s.unused()).duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn sessions_list(c: &Call) -> Result<Value, Fault> {
    let one = |s: &Arc<Session<Person>>| {
        let who = super::caller(c.server, s)?;
        Some(json!({"id": s.id, "name": who.name, "scope": who.scope.name(), "from": s.from, "since": s.since, "lastUsed": last_used(s), "current": s.id == c.caller.session}))
    };
    Ok(c.server.management.sessions.list().iter().filter_map(one).collect())
}

fn sessions_end(c: &Call) -> Result<Value, Fault> {
    let open = &c.server.management.sessions;
    log_off(c, |id| open.list().iter().find(|s| s.id == id).and_then(|s| super::caller(c.server, s)).map(|p| p.name), |id| open.end(id))
}

/// End the session of the id given; whose it was, for the log.
fn log_off(c: &Call, name: impl FnOnce(u64) -> Option<String>, end: impl FnOnce(u64) -> bool) -> Result<Value, Fault> {
    let id = c.params.get("id").and_then(Value::as_u64).ok_or_else(|| bad("\"id\" (a number) is required"))?;
    let name = name(id);
    if !end(id) {
        return Err(refused("They are not logged on any more."));
    }
    Ok(json!({ "name": name }))
}

// --- The Executive ---

/// How long a command that watches for keys (an echo test, a wait for
/// users to log off) goes on once the last key of a script is typed.
const UNTYPED: std::time::Duration = std::time::Duration::from_secs(if cfg!(test) { 1 } else { 60 });

/// Keys typed from a string, and what the Executive shows.  After the last
/// key its user has gone.
struct Script {
    keys: std::collections::VecDeque<u8>,
    out: String,
    /// How long commands have watched for keys since the last one.
    untyped: std::time::Duration,
}

impl crate::exec::term::Term for Script {
    fn put(&mut self, s: &str) -> std::io::Result<()> {
        if self.out.len() + s.len() > 4 * 1024 * 1024 {
            return Err(std::io::Error::other("output too long"));
        }
        self.out.push_str(s);
        Ok(())
    }

    fn key(&mut self) -> std::io::Result<u8> {
        self.keys.pop_front().ok_or_else(|| std::io::Error::from(std::io::ErrorKind::UnexpectedEof))
    }

    /// The next key comes once `wait` has passed, so that what is under way
    /// gets some time.
    fn key_within(&mut self, wait: std::time::Duration) -> std::io::Result<Option<u8>> {
        if self.keys.is_empty() && self.untyped >= UNTYPED {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        std::thread::sleep(wait);
        let key = self.keys.pop_front();
        if key.is_none() {
            self.untyped += wait;
        }
        Ok(key)
    }

    fn echoes(&self) -> bool {
        true
    }

    fn page(&self) -> usize {
        0
    }
}

fn executive_run(c: &Call) -> Result<Value, Fault> {
    let input = c.text("input")?;
    if input.len() > 64 * 1024 {
        return Err(bad("\"input\" is at most 64 KiB"));
    }
    // A line ends with RETURN, as typed at a terminal.
    let keys = input.bytes().map(|b| if b == b'\n' { b'\r' } else { b }).collect();
    let mut t = Script { keys, out: String::new(), untyped: std::time::Duration::ZERO };
    {
        let mut s = crate::exec::Session::new(c.server.clone(), &mut t, format!("management API ({})", c.caller.name), true);
        let user = crate::exec::User { name: c.caller.name.clone(), admin: true, key: None };
        s.info.set_user(Some(user.clone()), true);
        s.logon = crate::exec::Logon::Enabled(user);
        s.did("logged on");
        s.run();
    }
    Ok(json!({"output": t.out}))
}

/// How long `executive.open`, `send` and `read` wait for output.
const EXEC_WAIT: std::time::Duration = std::time::Duration::from_millis(250);

fn terminal_fault(r: super::terminal::Refusal) -> Fault {
    use super::terminal::Refusal;
    match r {
        Refusal::TooMany => Fault::new(REFUSED, format!("at most {} Executives can be open through the API at once", super::terminal::MAX_OPEN)),
        Refusal::NoSuchSession => bad("no such Executive: it was closed or logged off"),
        Refusal::CannotStart(e) => Fault::new(REFUSED, format!("cannot open an Executive: {e}")),
    }
}

fn exec_id(c: &Call) -> Result<u64, Fault> {
    c.number("id")?.ok_or_else(|| bad("\"id\" (a number) is required"))
}

/// How long to wait for output: `wait` milliseconds (at most 1000),
/// else EXEC_WAIT.
fn exec_wait(c: &Call) -> Result<std::time::Duration, Fault> {
    Ok(c.number("wait")?.map_or(EXEC_WAIT, |ms| std::time::Duration::from_millis(ms.min(1000))))
}

fn shown(s: super::terminal::Shown) -> Value {
    json!({"output": s.output, "open": s.open})
}

fn executive_open(c: &Call) -> Result<Value, Fault> {
    let t = &c.server.api_executives;
    let id = t.open(c.server, &c.caller.name).map_err(terminal_fault)?;
    let s = t.read(id, &c.caller.name, EXEC_WAIT).map_err(terminal_fault)?;
    Ok(json!({"id": id, "output": s.output, "open": s.open}))
}

fn executive_send(c: &Call) -> Result<Value, Fault> {
    let keys = c.text("keys")?;
    if keys.len() > super::terminal::MAX_KEYS {
        return Err(bad(format!("\"keys\" is at most {} bytes", super::terminal::MAX_KEYS)));
    }
    c.server.api_executives.send(exec_id(c)?, &c.caller.name, keys, exec_wait(c)?).map(shown).map_err(terminal_fault)
}

fn executive_read(c: &Call) -> Result<Value, Fault> {
    c.server.api_executives.read(exec_id(c)?, &c.caller.name, exec_wait(c)?).map(shown).map_err(terminal_fault)
}

fn executive_close(c: &Call) -> Result<Value, Fault> {
    c.server.api_executives.close(exec_id(c)?, &c.caller.name).map_err(terminal_fault)?;
    Ok(json!({}))
}
