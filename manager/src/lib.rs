//! Drongo Manager: a management console for Drongo servers.  It talks
//! to each server only through its JSON-RPC management API, so it can
//! manage servers on other machines and of other versions.
//!
//! - `client`: the log on and the API, over HTTP.
//! - `host`: the computer or the browser it runs on; the rest is the same
//!   in both.
//! - `model`: what the API answers, as types.
//! - `fleet`: the servers watched, each polled beside the window.
//! - `history`, `alarms`: trends and conditions from the polls.
//! - `saved`: the servers and preferences kept between runs.
//! - `archive_facts`: what a PARC archive download records about its files.
//! - `base64`: files sent to and from the API.
//! - `xerox_path`: paths on a volume, as Xerox software writes them.
//! - `i18n`: the words on screen, from the Fluent files in `locales/`.
//! - `ui`: the window.
//!
//! Rules for the pages:
//! - Nothing on the UI thread waits on the network: reads go through
//!   `ui::kit::Fetch`, changes through `ui::kit::Here::change` (or
//!   `confirm` when they are hard to take back), so every change is in
//!   Activity and its outcome shown in a note.
//! - A control that calls a method is made with `Here::button` or
//!   `Here::primary`, so a person without the role sees why they can't.
//! - What a server sends is parsed into `model` types; a part that does
//!   not parse is reported in the Overview, never unwrapped.
//! - Words on screen are for the person running the servers: say what
//!   happens and what to do, in plain sentences.  Leave out how it is
//!   done (polls, batches, scopes, sockets, files inside the prefix,
//!   method names) and numbers they never need, like the server's own
//!   processor number; a workstation's is shown where it is registered.
//! - Files sent to a server are picked with `host::pick` and sent one after
//!   another with `ui::kit::Batch`, which shows progress and one summary;
//!   one received is saved where the user picks in the Save As dialog
//!   (`ui::kit::save_pdf`), or with `ui::kit::save_in` never over a file
//!   already there, and the page says where.
//! - Files move in Browse Files, laid out as VSEmu's File Manager inside
//!   the page: two panes (this computer or a volume), copies between them
//!   queued in its Activity, attributes edited in its Inspector.  No
//!   entry is left out of a copy in silence: what can't be read, sent or
//!   kept whole is a failed transfer there, with its reason, to retry.
//!   Dates, versions and types go with a file, never only its bytes.
//! - A `MANIFEST.tsv` or `dircase.tsv` imported with other files says what
//!   those are (`archive_facts`): every way in applies it, asks nothing,
//!   and leaves the two files behind (`Transfers::archive_among`).
//! - A file's version is a property: the `!2` after its name is in paths
//!   sent to a server (`model::path_part`) and never on screen.  Paths on
//!   a volume are written and read by `xerox_path`: `[Aqua]<Boot>Alto>`.
//! - Plain text is read over the whole width of its window, in the
//!   computer's own monospaced font (`ui::viewer::Plain`, `ui::fixed`; in
//!   a browser, too).  Only what has pages of its own is shown on pages.
//! - Text on screen can be copied: labels and table cells stay
//!   selectable, and every field takes Cut, Copy and Paste from the keys
//!   and the Edit menu.  Commands live once, in `ui::menu`'s table, which
//!   makes both the in-window menu bar and the macOS menu bar.
//! - Every word on screen is a Fluent message (`t!`, see `i18n`), in
//!   `locales/en-US/<the page>.ftl`, and its id begins with that file's
//!   name; what is sent to a server never is.  How to edit them is in
//!   `locales/README.md`.
//! - Text is short: a label, a value, a state.  No sentence says what a
//!   page is for, repeats a label or tells how the program works.  A
//!   sentence stays where someone would do the wrong thing without it:
//!   before something is lost, and when something failed.  A tooltip only
//!   names an icon, says why a control is off, or how to write a value.
//! - About is one window (`ui::about`), Dunnock's too: the logo, small and
//!   centered, above the name and the version, and nothing else.
//! - A dialog holds what is behind it until it is answered; Escape
//!   cancels it (`ui::widgets::dialog_buttons`).
//! - Times are shown, copied and typed in this computer's time zone,
//!   through `ui::kit::stamp` and `ui::kit::parse_stamp`.

// First, so that `t!` is in scope in every module after it.
#[macro_use]
pub mod i18n;
pub mod host;
pub mod alarms;
pub mod archive_facts;
pub mod base64;
pub mod client;
pub mod file_types;
pub mod fleet;
pub mod history;
pub mod model;
pub mod saved;
#[cfg(not(target_family = "wasm"))]
pub mod system_print;
pub mod ui;
pub mod xerox_path;
