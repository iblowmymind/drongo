# xerox-documents

Opens Star, ViewPoint and GlobalView documents read only and draws their pages as the workstation shows them. It knows nothing of Drongo's server and depends on no other crate: files and fonts go in, pages come out.

```rust
let mut resources = Resources::default();
resources.fonts.add(&std::fs::read("Classic10.NovaFont")?)?;
let document = Document::open(&std::fs::read("Report")?)?;
for n in 0..document.pages() {
    let page = document.draw(n, &resources, View::Printed)?;
}
```

A document is the stored content of its file, without its attributes. The screen fonts and the hyphenation dictionary belong to Xerox's software and are not kept here.

`cargo run --example draw-document DOCUMENT FONTS OUT` writes each page as a picture.

What is covered, and how it was compared with the real software: [docs/DOCUMENTS.md](../docs/DOCUMENTS.md).
