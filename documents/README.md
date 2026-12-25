# xerox-documents

Opens Star, ViewPoint and GlobalView documents read only and draws their pages as the workstation shows them. It knows nothing of Drongo's server and depends on no other crate: files and fonts go in, pages come out.

```rust
let store = Store::open("fonts".as_ref())?;
store.install(&std::fs::read("GVWin_2.1.iso")?)?;
let resources = store.resources();
let document = Document::open(&std::fs::read("Report")?)?;
for n in 0..document.pages() {
    let page = document.draw(n, &resources, View::Printed)?;
}
```

A document is the stored content of its file, without its attributes. The screen fonts and hyphenation dictionaries belong to Xerox's software and are not kept here. `Store::install` finds them in whatever they shipped in: an image of a GlobalView disc, an application file, or a font by itself. `Document::missing` names the fonts a document uses that are not installed.

`cargo run --example draw-document DOCUMENT FONTS OUT` writes each page as a picture.

Documents of the Xerox 860 word processor open with `x860::Document`, which needs no fonts.

What is covered, and how it was compared with the real software: [docs/DOCUMENTS.md](../docs/DOCUMENTS.md).
