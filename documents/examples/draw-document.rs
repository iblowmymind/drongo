//! Draws the pages of a stored document: draw-document DOCUMENT FONTS OUT,
//! where FONTS is
//! a folder of screen fonts and perhaps the lexicon `us`, and OUT gets
//! page-1.ppm and on.
use xerox_documents::{Document, Lexicon, Resources, View};
use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [document, folder, out] = args.as_slice() else {
        return Err("draw-document DOCUMENT FONTS OUT".into());
    };
    let mut files = std::fs::read_dir(folder)?.map(|f| f.map(|f| f.path())).collect::<Result<Vec<_>, _>>()?;
    files.sort();
    let mut resources = Resources::default();
    for file in files {
        let bytes = std::fs::read(&file)?;
        if file.ends_with("us") {
            resources.english = Some(Lexicon::open(&bytes).map_err(|e| e.to_string())?);
        } else if let Err(e) = resources.fonts.add(&bytes) {
            eprintln!("{}: {e}", file.display());
        }
    }
    let document = Document::open(&std::fs::read(document)?).map_err(|e| e.to_string())?;
    for n in 0..document.pages() {
        let picture = document.draw(n, &resources, View::Printed).map_err(|e| e.to_string())?;
        let mut file = std::fs::File::create(format!("{out}/page-{}.ppm", n + 1))?;
        writeln!(file, "P6 {} {} 255", picture.size.width, picture.size.height)?;
        file.write_all(picture.pixels.as_flattened())?;
    }
    Ok(())
}
