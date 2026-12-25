//! Drongo Client: a person's files, documents, mail and printing on a
//! Drongo server, for when no Xerox workstation is at hand.
//!
//! - `link`: the calls to the server and their answers; a [`link::Wire`]
//!   carries them (`http`).
//! - `model`: what the server answers, as types.
//! - `theme` (the manager's): the name and the colors its page chose.
//! - `art`: the icons, and pictures the server sends; `icons`: the Xerox
//!   icons as the workstation has them, once they are installed.
//! - `transfers`: files on their way up, down and across.
//! - `app`: the window, from log on to log off; `ui`: its pages.
//!
//! Rules, besides the manager's own (`drongo_manager`), whose look, tables
//! and controls the client is built of:
//! - The Xerox icons are for files, in the File Manager and on the
//!   Desktop.  Everything else has the client's own (`art::App`).
//! - Nothing a document, a letter or a picture says is run or followed:
//!   text is drawn as text and pages come from the server as pictures.
//! - A refusal is a code from the server; `link::Problem::words` says it.
//! - A page works at a phone's width too (`ui::narrow`).

// First, so that `t!` is in scope in every module after it.
#[macro_use]
extern crate drongo_manager;

pub mod app;
pub mod art;
pub mod http;
mod icons;
pub mod link;
pub mod model;
pub mod transfers;
mod ui;
pub mod words;

pub use drongo_manager::ui::theme;
