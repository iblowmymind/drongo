//! A small PDF writer for print jobs: raster pages become 1-bit images,
//! color pages 24-bit images, text pages use the standard Courier font (no embedding
//! needed).

use super::settings::Plex;
use super::{Job, Page, Paper};
use std::borrow::Borrow;

struct Writer {
    out: Vec<u8>,
    offsets: Vec<usize>,
}

impl Writer {
    fn obj(&mut self, id: usize, body: &[u8]) {
        while self.offsets.len() <= id {
            self.offsets.push(0);
        }
        self.offsets[id] = self.out.len();
        self.out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        self.out.extend_from_slice(body);
        self.out.extend_from_slice(b"\nendobj\n");
    }

    fn stream(&mut self, id: usize, dict: &str, data: &[u8]) {
        let mut body = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
        body.extend_from_slice(data);
        body.extend_from_slice(b"\nendstream");
        self.obj(id, &body);
    }
}

pub fn deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

/// Escape text for a PDF string; characters outside printable ASCII become '?'.
fn pdf_string(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('(');
    for c in s.chars() {
        match c {
            '(' | ')' | '\\' => {
                o.push('\\');
                o.push(c);
            }
            ' '..='~' => o.push(c),
            _ => o.push('?'),
        }
    }
    o.push(')');
    o
}

/// Draws a page's image at the top left of a sheet `sheet` points high.
fn image(width: u32, height: u32, dpi: f32, sheet: f32) -> String {
    let (w, h) = (width as f32 * 72.0 / dpi, height as f32 * 72.0 / dpi);
    format!("q {w:.3} 0 0 {h:.3} 0 {:.3} cm /Im1 Do Q", sheet - h)
}

/// The PDF for `job`.
pub fn write(job: &Job) -> Vec<u8> {
    let sheets: Vec<(Paper, &Page)> = job.pages.iter().map(|p| (job.paper, p)).collect();
    write_sheets(&job.title, &sheets, Plex::Simplex)
}

/// The PDF of pages each on its own paper; two-sided, a viewer is asked
/// to print it so.
pub fn write_sheets<P: Borrow<Page>>(title: &str, sheets: &[(Paper, P)], plex: Plex) -> Vec<u8> {
    let mut w = Writer { out: b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec(), offsets: vec![0] };
    // 1 catalog, 2 pages, 3 font, then three objects per page:
    // page, contents, image (unused for text pages).
    let n = sheets.len();
    let page_id = |i: usize| 4 + 3 * i;
    let duplex = match plex {
        Plex::Simplex => "",
        Plex::Duplex => " /ViewerPreferences << /Duplex /DuplexFlipLongEdge >>",
        Plex::TumbleDuplex => " /ViewerPreferences << /Duplex /DuplexFlipShortEdge >>",
    };
    w.obj(1, format!("<< /Type /Catalog /Pages 2 0 R{duplex} >>").as_bytes());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", page_id(i))).collect();
    w.obj(2, format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).as_bytes());
    w.obj(3, b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>");
    let bold_id = page_id(n);
    w.obj(bold_id, b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier-Bold /Encoding /WinAnsiEncoding >>");
    for (i, (paper, page)) in sheets.iter().enumerate() {
        let (pw, ph) = (paper.width, paper.height);
        let (pid, cid, iid) = (page_id(i), page_id(i) + 1, page_id(i) + 2);
        let mut resources = format!("/Font << /F1 3 0 R /F2 {bold_id} 0 R >>");
        let content = match page.borrow() {
            Page::Raster { width, height, dpi, bits } => {
                w.stream(
                    iid,
                    &format!("/Type /XObject /Subtype /Image /Width {width} /Height {height} /BitsPerComponent 1 /ColorSpace /DeviceGray /Decode [1 0] /Filter /FlateDecode"),
                    &deflate(bits),
                );
                resources.push_str(&format!(" /XObject << /Im1 {iid} 0 R >>"));
                image(*width, *height, *dpi, ph)
            }
            Page::Color { width, height, dpi, rgb } => {
                w.stream(iid, &format!("/Type /XObject /Subtype /Image /Width {width} /Height {height} /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /FlateDecode"), rgb);
                resources.push_str(&format!(" /XObject << /Im1 {iid} 0 R >>"));
                image(*width, *height, *dpi, ph)
            }
            Page::Glyphs { glyphs } => {
                let mut s = String::from("BT\n");
                let mut font = (0u8, 0.0f32);
                for g in glyphs.iter().filter(|g| g.ch != ' ') {
                    let f = if g.bold { 2 } else { 1 };
                    if font != (f, g.size) {
                        s.push_str(&format!("/F{f} {:.2} Tf\n", g.size));
                        font = (f, g.size);
                    }
                    s.push_str(&format!("1 0 0 1 {:.2} {:.2} Tm {} Tj\n", g.x, ph - g.y, pdf_string(&g.ch.to_string())));
                }
                s.push_str("ET\n");
                for g in glyphs.iter().filter(|g| g.underline) {
                    let uy = ph - g.y - g.size * 0.15;
                    s.push_str(&format!("{:.2} w {:.2} {uy:.2} m {:.2} {uy:.2} l S\n", g.size * 0.06, g.x, g.x + g.size * 0.6));
                }
                w.obj(iid, b"null");
                s
            }
            Page::Text { lines, cpi, lpi } => {
                // Courier is 0.6 em wide.
                let size = 72.0 / (cpi * 0.6);
                let lead = 72.0 / lpi;
                let left = 18.0;
                let top = ph - lead * 0.8;
                let mut s = format!("BT /F1 {size:.3} Tf {lead:.3} TL {left:.3} {top:.3} Td\n");
                for (k, line) in lines.iter().enumerate() {
                    if k > 0 {
                        s.push_str("T* ");
                    }
                    s.push_str(&pdf_string(line));
                    s.push_str(" Tj\n");
                }
                s.push_str("ET");
                w.obj(iid, b"null");
                s
            }
        };
        w.stream(cid, "/Filter /FlateDecode", &deflate(content.as_bytes()));
        w.obj(
            pid,
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << {resources} >> /Contents {cid} 0 R >>").as_bytes(),
        );
    }
    let xref = w.out.len();
    let count = w.offsets.len();
    let mut x = format!("xref\n0 {count}\n0000000000 65535 f \n");
    for off in &w.offsets[1..] {
        x.push_str(&format!("{off:010} 00000 n \n"));
    }
    x.push_str(&format!("trailer\n<< /Size {count} /Root 1 0 R /Info << /Producer (Drongo) /Title {} >> >>\nstartxref\n{xref}\n%%EOF\n", pdf_string(title)));
    w.out.extend_from_slice(x.as_bytes());
    w.out
}

#[cfg(test)]
mod tests {
    use super::super::{Job, Page, Paper};

    #[test]
    fn writes_a_well_formed_pdf() {
        let job = Job {
            title: "test (1)".into(),
            paper: Paper::A4,
            pages: vec![
                Page::Text { lines: vec!["Hello (world)".into(), "second line".into()], cpi: 10.0, lpi: 6.0 },
                Page::Raster { width: 16, height: 2, dpi: 300.0, bits: vec![0xff, 0x00, 0x0f, 0xf0] },
            ],
        };
        let pdf = job.to_pdf();
        let s = String::from_utf8_lossy(&pdf);
        assert!(s.starts_with("%PDF-1.4"));
        assert!(s.contains("/Count 2"));
        assert!(s.contains("/MediaBox [0 0 595.28 841.89]"));
        assert!(s.trim_end().ends_with("%%EOF"));
        assert!(!s.contains("/Indexed"));
        // Every xref offset points at its object.
        let xref_at: usize = s.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        let table = &s[xref_at..];
        for (i, line) in table.lines().skip(3).take_while(|l| l.ends_with(" n ")).enumerate() {
            let off: usize = line[..10].parse().unwrap();
            assert!(s[off..].starts_with(&format!("{} 0 obj", i + 1)), "object {}", i + 1);
        }
    }

    #[test]
    fn a_color_page_is_an_image_of_its_dots() {
        let rgb = super::deflate(&[255, 0, 0, 0, 128, 0]);
        let job = Job { title: "t".into(), paper: Paper::LETTER, pages: vec![Page::Color { width: 2, height: 1, dpi: 300.0, rgb: rgb.clone() }] };
        let pdf = job.to_pdf();
        assert!(String::from_utf8_lossy(&pdf).contains("/Width 2 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceRGB"));
        assert!(pdf.windows(rgb.len()).any(|w| w == rgb));
    }
}
