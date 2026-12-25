//! The pixels of the pictures a server sends and a person chooses.

use eframe::egui;

/// The longest side of a picture taken.
pub const MAX_SIDE: usize = 8192;

/// The pixels of a PNG or a JPEG.
pub fn pixels(bytes: &[u8]) -> Option<egui::ColorImage> {
    let fits = |w: usize, h: usize| (1..=MAX_SIDE).contains(&w) && (1..=MAX_SIDE).contains(&h);
    let (size, rgba) = if bytes.starts_with(b"\x89PNG") {
        let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
        d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut r = d.read_info().ok()?;
        let (w, h) = (r.info().width as usize, r.info().height as usize);
        if !fits(w, h) {
            return None;
        }
        let mut buf = vec![0; r.output_buffer_size()?];
        let info = r.next_frame(&mut buf).ok()?;
        buf.truncate(info.buffer_size());
        let rgba = match info.color_type {
            png::ColorType::Rgba => buf,
            png::ColorType::GrayscaleAlpha => buf.as_chunks::<2>().0.iter().flat_map(|[g, a]| [*g, *g, *g, *a]).collect(),
            png::ColorType::Rgb => buf.as_chunks::<3>().0.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect(),
            png::ColorType::Grayscale => buf.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
            png::ColorType::Indexed => return None,
        };
        ([w, h], rgba)
    } else {
        let mut d = jpeg_decoder::Decoder::new(bytes);
        d.read_info().ok()?;
        let info = d.info()?;
        let (w, h) = (usize::from(info.width), usize::from(info.height));
        if !fits(w, h) {
            return None;
        }
        let buf = d.decode().ok()?;
        let rgba = match info.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => buf.as_chunks::<3>().0.iter().flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect(),
            jpeg_decoder::PixelFormat::L8 => buf.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
            jpeg_decoder::PixelFormat::L16 | jpeg_decoder::PixelFormat::CMYK32 => return None,
        };
        ([w, h], rgba)
    };
    (rgba.len() == size.iter().product::<usize>() * 4).then(|| egui::ColorImage::from_rgba_unmultiplied(size, &rgba))
}

/// The most memory the pictures of pages kept take, in pixels.
const KEPT: usize = 40 << 20;
/// The most asked for at once: pages scrolled past quickly wait their turn.
pub const AT_ONCE: usize = 4;

/// Which of the pictures kept have to go, each given by the frame it was
/// last shown in and its pixels: those shown in this frame or before.  What
/// is on the page now stays whatever it takes.
pub fn spent(kept: impl Iterator<Item = (u64, usize)>, now: u64) -> Option<u64> {
    let mut sizes: Vec<(u64, usize)> = kept.collect();
    sizes.sort_unstable_by_key(|(used, _)| std::cmp::Reverse(*used));
    let mut room = KEPT;
    let first = sizes.into_iter().find(|(_, size)| {
        let full = *size > room;
        room = room.saturating_sub(*size);
        full
    });
    first.map(|(used, _)| used.min(now.saturating_sub(2)))
}

/// A picture to be shown at any size.  One the graphics cannot hold is made
/// smaller.
pub fn texture(ctx: &egui::Context, name: &str, image: egui::ColorImage) -> egui::TextureHandle {
    let most = ctx.input(|i| i.max_texture_side).max(1);
    let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
    ctx.load_texture(name, within(image, most), options)
}

/// The picture with no side longer than `most`, whole pixels left out.
fn within(image: egui::ColorImage, most: usize) -> egui::ColorImage {
    let [w, h] = image.size;
    let k = w.max(h).div_ceil(most);
    if k <= 1 {
        return image;
    }
    let pixels: Vec<egui::Color32> = image.pixels.chunks_exact(w).step_by(k).flat_map(|row| row.iter().step_by(k).copied()).collect();
    egui::ColorImage::new([w.div_ceil(k), h.div_ceil(k)], pixels)
}

/// Each pixel as four: a page is the workstation's own pixels, which stay
/// sharp when it is shown larger, and are themselves again at its own size.
pub fn doubled(image: egui::ColorImage) -> egui::ColorImage {
    let [w, h] = image.size;
    if w == 0 || w.max(h) > MAX_SIDE / 4 {
        return image;
    }
    let mut out = Vec::with_capacity(4 * w * h);
    for row in image.pixels.chunks_exact(w) {
        for _ in 0..2 {
            out.extend(row.iter().flat_map(|p| [*p, *p]));
        }
    }
    egui::ColorImage::new([2 * w, 2 * h], out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    #[test]
    fn a_picture_the_graphics_cannot_hold_is_made_smaller() {
        let image = egui::ColorImage::filled([10, 3], Color32::RED);
        assert_eq!((within(image.clone(), 10).size, within(image.clone(), 4).size, within(image, 4).pixels.len()), ([10, 3], [4, 1], 4));
    }

    #[test]
    fn the_pictures_shown_longest_ago_go_first_and_those_on_the_page_stay() {
        let half = KEPT / 2;
        assert_eq!(spent([(9, half), (8, half)].into_iter(), 9), None);
        assert_eq!(spent([(3, 1), (9, half), (8, half)].into_iter(), 9), Some(3));
        assert_eq!(spent([(9, KEPT), (9, KEPT)].into_iter(), 9), Some(7));
    }

    #[test]
    fn a_picture_that_is_none_or_far_too_large_is_refused() {
        assert!(pixels(b"<svg onload=alert(1)>").is_none());
        assert!(pixels(b"\x89PNG\r\n\x1a\nnothing more").is_none());
        let mut bytes = Vec::new();
        let mut e = png::Encoder::new(&mut bytes, 2, 1);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&[255, 0, 0, 0, 0, 255]).unwrap();
        assert_eq!(pixels(&bytes).unwrap().pixels, [Color32::from_rgb(255, 0, 0), Color32::from_rgb(0, 0, 255)]);
    }
}
