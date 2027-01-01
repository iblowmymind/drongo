//! The text of a page that is a picture, laid invisible over it: any PDF
//! viewer can then find, select and copy it, and so can Drongo's own.

use super::{after, deflate, Writer};
use xerox_documents::reading::Line;

/// The width of every character of the font, in thousandths of its size.
const WIDTH: f64 = 500.0;
/// The most bytes a page's contents come to.
const MOST: usize = 16 << 20;

/// The page's text as contents of the page, its font named F3; `sheet` is
/// the sheet's height.
pub(super) fn contents(lines: &[Line], sheet: f32) -> String {
    let mut s = String::from("\nBT\n3 Tr\n");
    for l in lines {
        if l.size <= 0.0 || l.text.is_empty() {
            continue;
        }
        let (x, y) = l.toward;
        s.push_str(&format!("{x:.4} {:.4} {y:.4} {x:.4} {:.2} {:.2} Tm /F3 {:.3} Tf", -y, l.at.0, sheet - l.at.1, l.size));
        // Each as wide as it was printed: a viewer takes a gap for a space.
        let mut at = 0.0;
        for (c, end) in l.text.chars().zip(&l.ends) {
            let mut two = [0; 2];
            let code = c.encode_utf16(&mut two);
            let code = if let [one] = code { *one } else { 0xFFFD };
            let wide = tenth((f64::from(*end) - at) / percent(l.size));
            let wide = if wide < 0.0 { wide.clamp(-10_000.0, -0.1) } else { wide.clamp(0.1, 10_000.0) };
            s.push_str(&format!(" {wide} Tz <{code:04X}> Tj"));
            at += wide * percent(l.size);
        }
        s.push('\n');
    }
    s.push_str("ET");
    s
}

fn tenth(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// A hundredth of a character's own width, in points.
fn percent(size: f32) -> f64 {
    f64::from(size) * WIDTH / 1000.0 / 100.0
}

/// The lines `contents` wrote; None if the page has no text of this kind.
pub(super) fn read(stream: &[u8], sheet: f32) -> Option<Vec<Line>> {
    let s = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(stream, MOST).ok()?;
    let (_, s) = std::str::from_utf8(&s).ok()?.split_once("\nBT\n3 Tr\n")?;
    Some(s.lines().filter_map(|l| line(l, sheet)).collect())
}

fn line(s: &str, sheet: f32) -> Option<Line> {
    let (place, shown) = s.split_once(" Tf ")?;
    let mut n = place.split(' ').filter_map(|w| w.parse::<f32>().ok()).filter(|v| v.is_finite());
    let [x, _, y, _, left, up, size] = std::array::from_fn(|_| n.next());
    let size = size?;
    let (mut text, mut ends, mut at) = (String::new(), Vec::new(), 0.0);
    for c in shown.split_terminator(" Tj") {
        let (wide, code) = c.trim_start().split_once(" Tz <")?;
        at += wide.parse::<f64>().ok()? * percent(size);
        text.push(char::from_u32(u32::from_str_radix(code.strip_suffix('>')?, 16).ok()?)?);
        ends.push(at as f32);
    }
    Some(Line { at: (left?, sheet - up?), toward: (x?, y?), size, text, ends })
}

/// The stream of an object `write_sheets` wrote.
pub(super) fn stream(object: &[u8]) -> Option<&[u8]> {
    let begin = object.windows(7).position(|w| w == b"stream\n")?;
    let length = after(&object[..begin], "/Length ")?;
    object.get(begin + 7..)?.get(..length)
}

/// Write the font: two-byte codes that are Unicode's, and one character
/// for all of them, a box, which is never drawn: viewers mark selected text
/// by it.
pub(super) fn font(w: &mut Writer, id: usize) {
    let own = |n: usize| id + n;
    let system = "/CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >>";
    w.obj(own(0), format!("<< /Type /Font /Subtype /Type0 /BaseFont /DrongoText /Encoding /Identity-H /DescendantFonts [{} 0 R] /ToUnicode {} 0 R >>", own(1), own(5)).as_bytes());
    w.obj(own(1), format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /DrongoText {system} /FontDescriptor {} 0 R /DW {WIDTH} /CIDToGIDMap {} 0 R >>", own(2), own(4)).as_bytes());
    w.obj(own(2), format!("<< /Type /FontDescriptor /FontName /DrongoText /Flags 5 /FontBBox [0 -250 {WIDTH} 750] /Ascent 750 /Descent -250 /CapHeight 700 /ItalicAngle 0 /StemV 80 /FontFile2 {} 0 R >>", own(3)).as_bytes());
    let file = true_type();
    w.stream(own(3), &format!("/Length1 {} /Filter /FlateDecode", file.len()), &deflate(&file));
    w.stream(own(4), "/Filter /FlateDecode", &deflate(&[0, 1].repeat(0x10000)));
    w.stream(own(5), "/Filter /FlateDecode", &deflate(to_unicode().as_bytes()));
}

fn to_unicode() -> String {
    let mut s = String::from("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
    // A range is within one first byte, and a hundred of them stand together.
    let sets: Vec<u8> = (0..=0xFF).collect();
    for sets in sets.chunks(100) {
        s.push_str(&format!("{} beginbfrange\n", sets.len()));
        sets.iter().for_each(|h| s.push_str(&format!("<{h:02X}00> <{h:02X}FF> <{h:02X}00>\n")));
        s.push_str("endbfrange\n");
    }
    s.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    s
}

/// A TrueType font of two characters, the first without a shape and the
/// second a box as wide as `WIDTH`.
fn true_type() -> Vec<u8> {
    fn words(w: &[u16]) -> Vec<u8> {
        w.iter().flat_map(|w| w.to_be_bytes()).collect()
    }
    let below = (-250_i16).cast_unsigned();
    // Version, revision, sum, magic; flags, units; two dates; box; style,
    // smallest size, direction, short places, format.
    let head = words(&[1, 0, 1, 0, 0, 0, 0x5F0F, 0x3CF5, 0, 1000, 0, 0, 0, 0, 0, 0, 0, 0, 0, below, 500, 750, 0, 8, 2, 0, 0]);
    let hhea = words(&[1, 0, 750, below, 0, 500, 0, 0, 500, 1, 0, 0, 0, 0, 0, 0, 0, 1]);
    let maxp = words(&[1, 0, 2, 4, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0]);
    // One outline: its box, its last point, no instructions; four points on
    // the outline, and how far each is from the one before it.
    let mut glyf = words(&[1, 0, below, 500, 750, 3, 0, 0x0101, 0x0101]);
    glyf.extend(words(&[0, 0, 500, 0, below, 1000, 0, (-1000_i16).cast_unsigned()]));
    // Both characters are as wide; the second only has a left side.
    let hmtx = words(&[500, 0, 0]);
    let tables = [(b"glyf", glyf), (b"head", head), (b"hhea", hhea), (b"hmtx", hmtx), (b"loca", words(&[0, 0, 17])), (b"maxp", maxp)];
    let sum = |b: &[u8]| b.chunks(4).fold(0_u32, |s, c| s.wrapping_add(c.iter().enumerate().fold(0, |w, (i, b)| w | u32::from(*b) << (24 - 8 * i))));
    let made = |tables: &[(&[u8; 4], Vec<u8>)]| {
        let mut out = words(&[1, 0, 6, 64, 2, 32]);
        let mut at = out.len() + 16 * tables.len();
        for (name, data) in tables {
            out.extend_from_slice(*name);
            for v in [sum(data), at as u32, data.len() as u32] {
                out.extend(v.to_be_bytes());
            }
            at += data.len().next_multiple_of(4);
        }
        for (_, data) in tables {
            out.extend_from_slice(data);
            out.resize(out.len().next_multiple_of(4), 0);
        }
        out
    };
    // The sum of the whole goes in the head, whose own is without it.
    let whole = 0xB1B0_AFBA_u32.wrapping_sub(sum(&made(&tables)));
    let mut out = made(&tables);
    if let Some(at) = out.windows(4).position(|w| w == [0x5F, 0x0F, 0x3C, 0xF5]) {
        out[at - 4..at].copy_from_slice(&whole.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::{write_sheets, Reader, Sheet};
    use crate::print::{settings::Plex, Page, Paper};
    use xerox_documents::reading::Line;

    fn line(text: &str) -> Line {
        Line { at: (72.0, 100.5), toward: (0.0, -1.0), size: 12.0, text: text.into(), ends: (1..=text.chars().count()).map(|n| n as f32 * 7.25).collect() }
    }

    fn pdf(text: &[Line]) -> Vec<u8> {
        let page = Page::Raster { width: 8, height: 1, dpi: 300.0, bits: vec![0xF0] };
        write_sheets("t", &[Sheet { paper: Paper::A4, page: &page, text }, Sheet { paper: Paper::A4, page: &page, text: &[] }], Plex::Simplex)
    }

    #[test]
    fn a_pages_text_reads_back_where_it_was_and_the_picture_stays() {
        let text = [line("A <b> [c] (d) \\"), line("é 日本")];
        let pdf = pdf(&text);
        let r = Reader::open(&pdf).unwrap();
        let read = r.text(1).unwrap();
        assert_eq!(read.iter().map(|l| &l.text).collect::<Vec<_>>(), text.iter().map(|l| &l.text).collect::<Vec<_>>());
        for (a, b) in read.iter().zip(&text) {
            assert_eq!((a.toward, a.size), (b.toward, b.size));
            assert!((a.at.0 - b.at.0).abs() < 0.02 && (a.at.1 - b.at.1).abs() < 0.02);
            assert!(a.ends.iter().zip(&b.ends).all(|(a, b)| (a - b).abs() < 0.05), "{a:?}");
        }
        assert_eq!(r.page(1).unwrap().image.unwrap().rows, [0xF0]);
        assert_eq!((r.text(2), r.text(3)), (Some(Vec::new()), None));
    }

    #[test]
    fn a_letter_is_as_wide_as_it_was_printed_so_that_no_gap_reads_as_a_space() {
        let wide = Line { ends: vec![3.0, 15.0], ..line("im") };
        let drawn = super::contents(&[wide], 800.0);
        assert!(drawn.ends_with(" 12.000 Tf 50 Tz <0069> Tj 200 Tz <006D> Tj\nET"), "{drawn}");
    }

    #[test]
    fn a_pdf_without_text_has_no_font_for_it() {
        let has = |b: Vec<u8>| b.windows(10).any(|w| w == b"DrongoText");
        assert!(!has(pdf(&[])) && has(pdf(&[line("a")])));
    }

    #[test]
    fn the_box_font_adds_up_as_true_type_says() {
        let f = super::true_type();
        let sum = f.chunks(4).fold(0_u32, |s, c| s.wrapping_add(u32::from_be_bytes([c[0], c[1], c[2], c[3]])));
        assert_eq!((f.len() % 4, sum), (0, 0xB1B0_AFBA));
    }
}
