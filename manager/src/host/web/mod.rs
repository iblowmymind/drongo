//! A browser's page.

#[path = "files.rs"]
pub mod fs;
mod js;
mod letters;

pub use fs::home;
pub use letters::{draws_letters, fixed_font};

use super::{Dropped, Instant, Pick};
use eframe::egui;
use wasm_bindgen_futures::spawn_local;
use std::cell::RefCell;
use std::future::Future;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;
use wasm_bindgen::prelude::*;

thread_local! {
    static WAKE: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
}

/// Draw another frame: something came from outside of one.
fn wake() {
    WAKE.with_borrow(|w| w.iter().for_each(egui::Context::request_repaint));
}

/// The canvas a page is drawn in (web/index.html).
const CANVAS: &str = "page";

/// Open a program's window as this page: `start` makes it, and what it
/// gives draws each frame.
pub fn open<F: FnMut(&mut egui::Ui) + 'static>(start: impl FnOnce(&egui::Context) -> F + 'static) {
    spawn_local(async {
        let Some(canvas) = web_sys::window().and_then(|w| w.document()?.get_element_by_id(CANVAS)?.dyn_into::<web_sys::HtmlCanvasElement>().ok()) else { return };
        let page = |cc: &eframe::CreationContext<'_>| {
            WAKE.set(Some(cc.egui_ctx.clone()));
            fs::watch_drops();
            js::watch_copies();
            js::keep_find();
            js::watch_typing();
            Ok(Box::new(Page(start(&cc.egui_ctx))) as Box<dyn eframe::App>)
        };
        if let Err(e) = eframe::WebRunner::new().start(canvas, eframe::WebOptions::default(), Box::new(page)).await {
            js::say(&words(&e));
        }
    });
}

/// The window, and the few things a page does after each frame.
struct Page<F>(F);

impl<F: FnMut(&mut egui::Ui)> eframe::App for Page<F> {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        (self.0)(root);
        if !trusted() {
            root.ctx().output_mut(|o| {
                o.commands.retain(|c| {
                    let egui::OutputCommand::CopyText(text) = c else { return true };
                    js::copy(text);
                    false
                });
            });
        }
    }
}

/// An error a browser gave, in its words.
fn words(e: &JsValue) -> String {
    e.dyn_ref::<js_sys::Error>().map_or_else(|| format!("{e:?}"), |e| String::from(e.message()))
}

fn failed(e: &JsValue) -> io::Error {
    io::Error::other(words(e))
}

/// Do `work` beside the window, between its frames.
pub fn spawn(_name: String, work: impl FnOnce() -> Work + 'static) -> io::Result<()> {
    spawn_local(work());
    Ok(())
}

pub type Work = std::pin::Pin<Box<dyn Future<Output = ()>>>;

pub struct Inbox<T>(futures_channel::mpsc::UnboundedReceiver<T>);
pub struct Outbox<T>(futures_channel::mpsc::UnboundedSender<T>);

pub fn channel<T>() -> (Outbox<T>, Inbox<T>) {
    let (tx, rx) = futures_channel::mpsc::unbounded();
    (Outbox(tx), Inbox(rx))
}

impl<T> Outbox<T> {
    pub fn send(&self, t: T) -> bool {
        self.0.unbounded_send(t).is_ok()
    }
}

pub enum Heard<T> {
    Got(T),
    Late,
    Closed,
}

impl<T> Inbox<T> {
    pub async fn next(&mut self, until: Instant) -> Heard<T> {
        use futures_util::{future, StreamExt};
        let wait = std::pin::pin!(js::sleep(millis(until.saturating_duration_since(Instant::now()))));
        match future::select(self.0.next(), wait).await {
            future::Either::Left((Some(t), _)) => Heard::Got(t),
            future::Either::Left((None, _)) => Heard::Closed,
            future::Either::Right(_) => Heard::Late,
        }
    }
}

fn millis(d: Duration) -> u32 {
    u32::try_from(d.as_millis()).unwrap_or(u32::MAX).min(i32::MAX as u32)
}

/// The address the page is from, `host:port`.
pub fn address() -> String {
    web_sys::window().and_then(|w| w.location().host().ok()).unwrap_or_default()
}

/// The name of the program's page this one was last left on, empty for
/// its first.
pub fn shown() -> String {
    js::shown()
}

/// Come back to this one when the browser loads the page again.
pub fn show(name: &str) {
    js::show(name);
}

/// One request to the server this page is from, or through it to `server`:
/// the status and body of its answer.
pub async fn post(path: &str, server: &str, idle: u64, body: &str, wait: Duration) -> Result<(u16, Vec<u8>), String> {
    let answer = js::post(path, server, idle as f64, body, millis(wait)).await.map_err(|e| words(&e))?;
    let status = answer.get(0).as_f64().unwrap_or(0.) as u16;
    Ok((status, js_sys::Uint8Array::new(&answer.get(1)).to_vec()))
}

/// The picker's answer, once the person has given it.
pub(crate) struct Picked(Rc<RefCell<Option<Vec<PathBuf>>>>);

impl Picked {
    pub(crate) fn take(&mut self) -> Option<Vec<PathBuf>> {
        self.0.borrow_mut().take()
    }
}

/// Open the browser's file picker.  It takes one folder at a time.
pub fn pick(_title: &str, what: Pick) -> super::Picking {
    let answer = Rc::new(RefCell::new(None));
    let to = answer.clone();
    spawn_local(async move {
        let picked = js::pick(what == Pick::Files, what == Pick::Folders).await.unwrap_or_default();
        *to.borrow_mut() = Some(fs::take_in(&picked));
        wake();
    });
    super::Picking(Picked(answer))
}

/// Have the browser save a file; where it goes is the browser's to say.
pub fn save_as(_title: &str, name: &str, _filter: (&str, &[&str]), bytes: &[u8]) -> io::Result<Option<PathBuf>> {
    js::download(name, bytes);
    Ok(Some(PathBuf::from(name)))
}

pub fn downloads() -> Option<PathBuf> {
    Some(home())
}

/// The languages the browser asks pages for.
pub fn languages() -> Vec<String> {
    web_sys::window().map(|w| w.navigator().languages().iter().filter_map(|l| l.as_string()).collect()).unwrap_or_default()
}

/// Ask for the clipboard's text, which `then` gets if the browser and the
/// person let it.
pub fn paste(then: impl FnOnce(String) + 'static) -> bool {
    spawn_local(async move {
        if let Some(text) = js::paste_text().await.ok().and_then(|t| t.as_string()).filter(|t| !t.is_empty()) {
            then(text);
            wake();
        }
    });
    true
}

/// Whether the page may write the clipboard itself.
pub fn trusted() -> bool {
    web_sys::window().is_some_and(|w| w.is_secure_context())
}

/// Print a PDF, always through the browser's print dialog.
pub fn print_pdf(_name: &str, data: &str, _dialog: bool) -> Result<(), String> {
    let bytes = crate::base64::decode(data).ok_or_else(|| t!("shared-damaged-file"))?;
    js::print_pdf(&bytes);
    Ok(())
}

/// What `keep` kept in this browser as `key`.
pub fn kept(key: &Path) -> io::Result<Option<Vec<u8>>> {
    let text = storage()?.get_item(&key.to_string_lossy()).map_err(|e| failed(&e))?;
    Ok(text.map(String::into_bytes))
}

/// Keep text between visits.
pub fn keep(key: &Path, text: &[u8]) -> io::Result<()> {
    storage()?.set_item(&key.to_string_lossy(), &String::from_utf8_lossy(text)).map_err(|e| failed(&e))
}

fn storage() -> io::Result<web_sys::Storage> {
    web_sys::window().and_then(|w| w.local_storage().ok().flatten()).ok_or_else(|| ErrorKind::Unsupported.into())
}

pub fn settings_path() -> Option<PathBuf> {
    Some("drongo-manager".into())
}

/// Nothing: no server's files are on the computer the browser is on.
pub fn pick_path(_filter: (&str, &[&str]), _save: bool) -> Option<PathBuf> {
    None
}

/// Where in the window files were last dragged over it.
pub fn dragged_at(ctx: &egui::Context) -> Option<egui::Pos2> {
    fs::over().map(|(x, y)| egui::pos2(x, y) / ctx.zoom_factor())
}

/// What was dropped on the page since the last frame, in the tree now.
pub fn take_dropped(_ctx: &egui::Context) -> Dropped {
    fs::take_dropped()
}
