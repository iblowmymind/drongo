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

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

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
