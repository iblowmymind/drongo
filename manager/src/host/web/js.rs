//! `web/host.js`, as Rust calls it.

use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/web/host.js")]
extern "C" {
    pub async fn sleep(ms: u32);

    #[wasm_bindgen(catch)]
    pub async fn post(path: &str, server: &str, idle: f64, body: &str, ms: u32) -> Result<js_sys::Array, JsValue>;

    #[wasm_bindgen(js_name = readNow, catch)]
    pub fn read_now(file: &web_sys::File, start: f64, end: f64) -> Result<Vec<u8>, JsValue>;

    #[wasm_bindgen(catch)]
    pub async fn pick(many: bool, folder: bool) -> Result<js_sys::Array, JsValue>;

    #[wasm_bindgen(js_name = watchDrops)]
    pub fn watch_drops(over: &Closure<dyn FnMut(f32, f32)>, dropped: &Closure<dyn FnMut(js_sys::Array, js_sys::Array)>);

    pub fn download(name: &str, bytes: &[u8]);

    #[wasm_bindgen(js_name = printPdf)]
    pub fn print_pdf(bytes: &[u8]);

    #[wasm_bindgen(js_name = watchCopies)]
    pub fn watch_copies();

    #[wasm_bindgen(js_name = watchTyping)]
    pub fn watch_typing();

    #[wasm_bindgen(js_name = keepFind)]
    pub fn keep_find();

    /// Say in the page why there is no program in it.
    pub fn say(text: &str);

    pub fn copy(text: &str);

    /// A letter as the browser draws it, in pixels.
    pub type Letter;

    #[wasm_bindgen(js_name = drawLetter)]
    pub fn letter(text: &str, size: f32) -> Option<Letter>;

    #[wasm_bindgen(method, getter)]
    pub fn width(this: &Letter) -> u32;
    #[wasm_bindgen(method, getter)]
    pub fn height(this: &Letter) -> u32;
    /// How far the picture begins left of where the letter is put.
    #[wasm_bindgen(method, getter)]
    pub fn left(this: &Letter) -> f32;
    /// How far it begins above the line.
    #[wasm_bindgen(method, getter)]
    pub fn above(this: &Letter) -> f32;
    #[wasm_bindgen(method, getter)]
    pub fn advance(this: &Letter) -> f32;
    #[wasm_bindgen(method, getter)]
    pub fn pixels(this: &Letter) -> Vec<u8>;

    pub fn shown() -> String;

    pub fn show(name: &str);

    #[wasm_bindgen(js_name = pasteText, catch)]
    pub async fn paste_text() -> Result<JsValue, JsValue>;
}
