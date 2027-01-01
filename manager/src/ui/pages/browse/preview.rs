//! A file opened to be read: a document, an Interpress master, a picture or
//! text, from either pane or a floppy.  The server draws it, since it has
//! the fonts: a file of a volume is named to it, any other is sent.

use super::*;
use crate::model::{Preview, Previewed, Texts};
use crate::ui::viewer::{self, Detail, Kind, Plain, Served, Viewer, Worded};

/// The largest file that is sent to be shown.
const MOST: u64 = 16 << 20;

/// What a pane has open to read, or is opening.
pub struct Reading {
    side: Side,
    place: Place,
    name: String,
    book: bool,
    params: Value,
    fetch: Fetch<Preview>,
    open: Option<Open>,
}

enum Open {
    Text(Box<Plain>),
    Pages { id: String, viewer: Box<Viewer>, pictures: Served, texts: Fetch<Texts> },
}

/// Whether `item` can be opened to be read: a whole file.
pub fn readable(item: &Item) -> bool {
    !item.folder && item.pages.is_none() && !item.application()
}

impl Reading {
    pub fn new(side: Side, place: Place, item: &Item) -> Result<Reading, String> {
        if let Size::Bytes(b) = item.size {
            if b > MOST {
                return Err(t!("file-manager-preview-too-large", name = item.name, most = kit::bytes(MOST as f64)));
            }
        }
        let sent = |file_type: Option<u32>, data: &[u8]| json!({"type": file_type, "data": crate::base64::encode(data)});
        let params = match (&item.source, &place) {
            (Source::Host(path), _) => sent(None, &kit::read_file(path)?),
            (Source::Floppy(_, floppy::Entry::Folder(_)), _) => return Err(t!("file-manager-preview-none", name = item.name)),
            (Source::Floppy(_, floppy::Entry::File(file)), _) => match file.as_ref() {
                floppy::OnFloppy::Named(parts) => match parts.item() {
                    Some(Ok(i)) => sent(Some(i.file_type), &i.data),
                    Some(Err(_)) | None => return Err(t!("file-manager-floppy-do-not-fit", name = item.name)),
                },
                floppy::OnFloppy::Boot { data, .. } => sent(None, data),
            },
            (Source::Server(_), Place::Server { volume, path }) => server_params(volume, path, item),
            (Source::Server(_), Place::Host(_) | Place::Floppy { .. }) => return Err(t!("file-manager-preview-none", name = item.name)),
        };
        Ok(Reading { side, place, name: item.name.clone(), book: item.book(), params, fetch: Fetch::default(), open: None })
    }

    /// What is being opened, until it is.
    pub fn opening(&self) -> Option<&str> {
        self.open.is_none().then_some(self.name.as_str())
    }
}

/// Ask for what is to be read, and show it over the page.
pub fn show(ctx: &egui::Context, here: &mut Here, st: &mut State) {
    let Some(mut r) = st.reading.take() else { return };
    let stays = match &mut r.open {
        // The pane has gone elsewhere meanwhile.
        None if st.pane(r.side).place != r.place => false,
        None => match opened(here, &mut r) {
            Ok(open) => {
                r.open = open;
                ctx.request_repaint();
                true
            }
            Err(why) => {
                st.pane_mut(r.side).error = Some(why);
                false
            }
        },
        Some(Open::Text(text)) => viewer::plain_reader(ctx, &r.name, text),
        Some(Open::Pages { id, viewer, pictures, texts }) => {
            let call = |n: usize, detail| (detail != Detail::Fine).then(|| ("fs.preview.page", json!({"id": id, "page": n + 1, "small": detail == Detail::Small})));
            let text = |n: usize| Some(("fs.preview.text", json!({"id": id, "page": n + 1})));
            let mut sheets = Worded { pages: pictures.by(ctx, here.conn, &call), texts, call: &text };
            viewer::reader(ctx, &r.name, viewer, &mut sheets)
        }
    };
    if stays {
        st.reading = Some(r);
    }
}

/// Ask the server to open the file, and take its answer when it comes.
fn opened(here: &mut Here, r: &mut Reading) -> Result<Option<Open>, String> {
    if !here.may("fs.file.preview") {
        return Err(t!("file-manager-preview-unavailable"));
    }
    r.fetch.poll(here.conn);
    let Some(answer) = r.fetch.value.take() else {
        if !r.fetch.loading() {
            r.fetch.request(here.conn, "fs.file.preview", r.params.take());
        }
        return Ok(None);
    };
    let Preview { id, shown } = answer.map_err(|why| format!("{}: {why}", r.name))?;
    let pages = |viewer| Open::Pages { id, viewer: Box::new(viewer), pictures: Served::default(), texts: Fetch::default() };
    Ok(Some(match shown {
        Previewed::Text { text } => Open::Text(Box::new(Plain::new(text))),
        Previewed::Picture { picture } => pages(Viewer::new(Kind::Picture, [picture])),
        Previewed::Pages { pages: sizes } if r.book => pages(Viewer::book(sizes)),
        Previewed::Pages { pages: sizes } => pages(Viewer::new(Kind::Pages, sizes)),
    }))
}
